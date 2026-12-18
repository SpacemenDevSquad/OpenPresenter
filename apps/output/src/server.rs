//! Serves the protocol to clients (the operator, later remotes).
//!
//! Each client gets two threads, so the window thread never waits on a
//! socket:
//! - a **reader** that decodes messages and hands them to the window thread
//!   through the event loop, and
//! - a **writer** that sends whatever the window thread queues for it. A
//!   slow or stuck client only fills its own queue; it can never stall the
//!   projector.
//!
//! The window thread owns all state and answers the handshake.

mod log_throttle;

use log_throttle::LogThrottle;
use protocol::{ClientMessage, Command, ServerMessage};
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

/// How long to wait before hanging up on a client whose hello we can't
/// read. An old operator retries at once, so this keeps it from spinning.
const UNREADABLE_HELLO_DELAY: Duration = Duration::from_secs(1);

/// At most one "dropping client" line a minute.
static DROPPED_CLIENTS: Mutex<LogThrottle> = Mutex::new(LogThrottle::new(Duration::from_secs(60)));

/// Identifies one connected client.
pub type ClientId = u64;

/// What the client threads report to the window thread.
#[derive(Debug)]
pub enum ClientEvent {
    /// A client said hello. The window thread answers through `sender`.
    Hello {
        /// The client.
        id: ClientId,
        /// The client's app version.
        app_version: String,
        /// The client's name, for logs.
        client: String,
        /// Queue of messages to send to it.
        sender: mpsc::Sender<ServerMessage>,
    },
    /// A client sent a command.
    Command {
        /// The client.
        id: ClientId,
        /// The command.
        command: Command,
    },
    /// A client disconnected (or broke the protocol and was dropped).
    Gone {
        /// The client.
        id: ClientId,
    },
}

/// Accepts clients forever on a background thread. `deliver` hands each
/// [`ClientEvent`] to the window thread.
pub fn start(
    server: ipc::Server,
    deliver: impl Fn(ClientEvent) + Clone + Send + 'static,
) -> std::io::Result<()> {
    thread::Builder::new()
        .name("accept-clients".into())
        .spawn(move || {
            let mut next_id: ClientId = 0;
            loop {
                match server.accept() {
                    Ok((reader, writer)) => {
                        next_id += 1;
                        serve_client(next_id, reader, writer, deliver.clone());
                    }
                    Err(error) => {
                        tracing::warn!(%error, "could not accept a client");
                        // Don't spin if accepting keeps failing.
                        thread::sleep(std::time::Duration::from_millis(200));
                    }
                }
            }
        })?;
    Ok(())
}

fn serve_client(
    id: ClientId,
    mut reader: ipc::LineReader,
    mut writer: ipc::LineWriter,
    deliver: impl Fn(ClientEvent) + Send + 'static,
) {
    let (sender, outbox) = mpsc::channel::<ServerMessage>();
    let writer_thread = thread::Builder::new()
        .name(format!("client-{id}-writer"))
        .spawn(move || {
            // Ends when the window thread drops the sender, or the client
            // stops reading (the socket breaks).
            for message in outbox {
                let rejected = matches!(message, ServerMessage::Rejected { .. });
                if let Err(error) = writer.write(&message) {
                    tracing::debug!(client = id, %error, "client stopped listening");
                    break;
                }
                if rejected {
                    break;
                }
            }
        });
    if let Err(error) = writer_thread {
        tracing::error!(%error, "could not start a client thread");
        return;
    }

    let reader_thread = thread::Builder::new()
        .name(format!("client-{id}-reader"))
        .spawn(move || {
            let mut sender = Some(sender);
            loop {
                match reader.read::<ClientMessage>() {
                    Ok(Some(ClientMessage::Hello {
                        app_version,
                        client,
                    })) => match sender.take() {
                        Some(sender) => deliver(ClientEvent::Hello {
                            id,
                            app_version,
                            client,
                            sender,
                        }),
                        None => {
                            tracing::warn!(client = id, "client said hello twice; dropping it");
                            break;
                        }
                    },
                    Ok(Some(ClientMessage::Command(command))) => {
                        if sender.is_some() {
                            tracing::warn!(client = id, "command before hello; dropping client");
                            break;
                        }
                        deliver(ClientEvent::Command { id, command });
                    }
                    Ok(None) => break,
                    Err(error) => {
                        if sender.is_some() {
                            // Most likely an operator of another version.
                            thread::sleep(UNREADABLE_HELLO_DELAY);
                        }
                        warn_dropped(id, &error);
                        break;
                    }
                }
            }
            deliver(ClientEvent::Gone { id });
        });
    if let Err(error) = reader_thread {
        tracing::error!(%error, "could not start a client thread");
    }
}

/// Logs a dropped client, unless one was logged in the last minute.
fn warn_dropped(id: ClientId, error: &dyn std::fmt::Display) {
    let allowed = match DROPPED_CLIENTS.lock() {
        Ok(mut throttle) => throttle.allow(Instant::now()),
        Err(_) => Some(0),
    };
    if let Some(skipped) = allowed {
        tracing::warn!(client = id, %error, also_dropped = skipped, "dropping client");
    }
}
