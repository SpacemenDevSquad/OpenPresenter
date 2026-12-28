//! The operator's link to the output engine (ADR-0001).
//!
//! A background thread keeps the link up, so the UI never waits on the
//! socket:
//! - it connects to the output engine, **starting it** if nothing answers;
//! - it says hello, and reports the output's state ([`LinkEvent::Welcome`])
//!   and every later event;
//! - if the link drops (the output crashed), it reports `Reconnecting`,
//!   starts the output again and reconnects;
//! - [`Link::shutdown`] sends `Shutdown` so the output closes with the
//!   operator.
//!
//! The output engine is started in its own process group, so it is not
//! killed along with the operator (for example by Ctrl+C in a terminal or a
//! crash): the projector must keep showing.

mod version_check;

use protocol::{ClientMessage, Command, Event, OutputState, ServerMessage};
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};
use version_check::{Verdict, VersionCheck};

/// How long to wait between connection attempts.
const RETRY_INTERVAL: Duration = Duration::from_millis(250);

/// Don't start the output engine again sooner than this after the last try,
/// so a starting engine gets time to open its socket.
const RESTART_INTERVAL: Duration = Duration::from_secs(3);

/// What the link reports to the UI.
#[derive(Debug)]
pub enum LinkEvent {
    /// Trying to reach the output engine for the first time.
    Connecting,
    /// Connected: the output's full current state.
    Welcome(Box<OutputState>),
    /// Something changed in the output.
    Event(Event),
    /// The link dropped; trying to restart and reconnect.
    Reconnecting,
    /// The output engine can't be started. The message is for the user.
    Failed(String),
    /// The output engine is another app version (this one), even after
    /// replacing an old one: the install is broken, so the operator quits.
    WrongVersion(String),
    /// An output engine too old to answer (v0.14 or earlier) is running
    /// and can't be told to quit: the user has to.
    OldEngine,
}

/// How a handshake with the output engine ended.
enum Handshake {
    Welcome(Box<OutputState>),
    Rejected(String),
    HungUp,
}

/// Messages from the UI thread to the link thread.
enum Outgoing {
    Command(Command),
    Shutdown(mpsc::Sender<()>),
}

/// Where commands go instead of the output engine, while this operator
/// mirrors another OpenPresenter (ADR-0024).
type Elsewhere = Box<dyn Fn(Command) + Send>;

/// Handle to the link thread.
pub struct Link {
    outgoing: mpsc::Sender<Outgoing>,
    elsewhere: std::sync::Mutex<Option<Elsewhere>>,
}

impl Link {
    /// Starts the link thread. `report` is called on that thread with every
    /// [`LinkEvent`]; it should hand them to the UI thread.
    pub fn start(
        output_arguments: Vec<String>,
        report: impl Fn(LinkEvent) + Send + Clone + 'static,
    ) -> std::io::Result<Self> {
        let (outgoing, incoming) = mpsc::channel();
        thread::Builder::new()
            .name("output-link".into())
            .spawn(move || run(&output_arguments, &incoming, &report))?;
        Ok(Self {
            outgoing,
            elsewhere: std::sync::Mutex::new(None),
        })
    }

    /// Sends a command. Commands sent while disconnected are dropped: the
    /// UI resends what matters after reconnecting.
    pub fn send(&self, command: Command) {
        if let Ok(elsewhere) = self.elsewhere.lock()
            && let Some(elsewhere) = elsewhere.as_ref()
        {
            elsewhere(command);
            return;
        }
        let _ = self.outgoing.send(Outgoing::Command(command));
    }

    /// Hands every command to `elsewhere` instead of the output engine, or
    /// (`None`) to the output engine again.
    pub(crate) fn send_elsewhere(&self, elsewhere: Option<Elsewhere>) {
        if let Ok(mut current) = self.elsewhere.lock() {
            *current = elsewhere;
        }
    }

    /// Closes the output engine and waits (briefly) until the message is
    /// on its way.
    pub fn shutdown(&self) {
        let (done, finished) = mpsc::channel();
        if self.outgoing.send(Outgoing::Shutdown(done)).is_ok() {
            let _ = finished.recv_timeout(Duration::from_secs(2));
        }
    }
}

/// Where the output engine binary is: next to the operator's own.
fn output_engine_path() -> std::io::Result<PathBuf> {
    let operator = std::env::current_exe()?;
    let folder = operator
        .parent()
        .ok_or_else(|| std::io::Error::other("the operator's folder is unknown"))?;
    Ok(folder.join(format!(
        "openpresenter-output{}",
        std::env::consts::EXE_SUFFIX
    )))
}

/// Starts the output engine in its own process group. It writes its own
/// log file (ADR-0016).
fn start_output_engine(arguments: &[String]) -> std::io::Result<()> {
    let path = output_engine_path()?;
    let mut command = std::process::Command::new(&path);
    command
        .args(arguments)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Own process group: a Ctrl+C or crash of the operator doesn't
        // reach the output.
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NEW_PROCESS_GROUP: same reason as above.
        command.creation_flags(0x0000_0200);
    }
    command.spawn().map_err(|error| {
        std::io::Error::new(
            error.kind(),
            format!("could not start {}: {error}", path.display()),
        )
    })?;
    tracing::info!("started the output engine");
    Ok(())
}

fn run(
    output_arguments: &[String],
    incoming: &mpsc::Receiver<Outgoing>,
    report: &(impl Fn(LinkEvent) + Clone + Send + 'static),
) {
    let socket = ipc::SocketName::for_current_user();
    let mut last_start: Option<Instant> = None;
    let mut check = VersionCheck::default();
    report(LinkEvent::Connecting);

    loop {
        // ----- connect, starting the output engine if needed -----
        let (mut reader, mut writer) = match ipc::connect(&socket) {
            Ok(pair) => pair,
            Err(_) => {
                if last_start.is_none_or(|started| started.elapsed() >= RESTART_INTERVAL) {
                    last_start = Some(Instant::now());
                    if let Err(error) = start_output_engine(output_arguments) {
                        tracing::error!(%error, "could not start the output engine");
                        report(LinkEvent::Failed(error.to_string()));
                    }
                }
                if !pause(incoming) {
                    return;
                }
                continue;
            }
        };

        // ----- handshake -----
        let verdict = match handshake(&mut reader, &mut writer) {
            Handshake::Welcome(state) => {
                tracing::info!("connected to the output engine");
                check.welcomed();
                report(LinkEvent::Welcome(state));
                None
            }
            Handshake::Rejected(app_version) => {
                tracing::warn!(
                    ours = crate::cli::VERSION,
                    output_engine = %app_version,
                    "the output engine is another version; it quits to make way"
                );
                // Start ours as soon as the old one has gone.
                last_start = None;
                Some(check.rejected(app_version, Instant::now()))
            }
            Handshake::HungUp => Some(check.hung_up(Instant::now())),
        };
        match verdict {
            None => {}
            // Never retry at once: an engine that keeps hanging up would
            // make this a busy loop.
            Some(Verdict::Retry) => {
                if !pause(incoming) {
                    return;
                }
                continue;
            }
            Some(Verdict::WrongVersion(app_version)) => {
                tracing::error!(
                    ours = crate::cli::VERSION,
                    output_engine = %app_version,
                    "the output engine is another version"
                );
                report(LinkEvent::WrongVersion(app_version));
                // Retrying won't help until the user reinstalls; the
                // operator quits.
                wait_for_shutdown(incoming);
                return;
            }
            Some(Verdict::OldEngine) => {
                tracing::error!("an output engine too old to answer is running");
                report(LinkEvent::OldEngine);
                wait_for_shutdown(incoming);
                return;
            }
        }

        // ----- connected: one thread reads events, this one sends -----
        let (lost, lost_signal) = mpsc::channel::<()>();
        let events_report = report.clone();
        let reader_thread = thread::Builder::new()
            .name("output-link-reader".into())
            .spawn(move || {
                loop {
                    match reader.read::<ServerMessage>() {
                        Ok(Some(ServerMessage::Event(event))) => {
                            events_report(LinkEvent::Event(event))
                        }
                        Ok(Some(_)) => {}
                        Ok(None) | Err(_) => break,
                    }
                }
                let _ = lost.send(());
            });
        if reader_thread.is_err() {
            continue;
        }

        loop {
            if lost_signal.try_recv().is_ok() {
                break;
            }
            match incoming.recv_timeout(RETRY_INTERVAL) {
                Ok(Outgoing::Command(command)) => {
                    if writer.write(&ClientMessage::Command(command)).is_err() {
                        break;
                    }
                }
                Ok(Outgoing::Shutdown(done)) => {
                    let _ = writer.write(&ClientMessage::Command(Command::Shutdown));
                    let _ = done.send(());
                    return;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                // The UI is gone without asking for a shutdown (a crash):
                // leave the output running.
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }

        // ----- lost the output engine: restart it -----
        tracing::warn!("lost the output engine; restarting it");
        report(LinkEvent::Reconnecting);
        // Allow an immediate restart: it's been running fine until now.
        last_start = None;
    }
}

/// Says hello and reads the answer.
fn handshake(reader: &mut ipc::LineReader, writer: &mut ipc::LineWriter) -> Handshake {
    let hello = ClientMessage::Hello {
        app_version: crate::cli::VERSION.into(),
        client: "operator".into(),
    };
    if writer.write(&hello).is_err() {
        return Handshake::HungUp;
    }
    match reader.read::<ServerMessage>() {
        Ok(Some(ServerMessage::Welcome { state })) => Handshake::Welcome(state),
        Ok(Some(ServerMessage::Rejected { app_version })) => Handshake::Rejected(app_version),
        _ => Handshake::HungUp,
    }
}

/// Waits before the next try, still honoring a shutdown request. False if
/// the link should end.
fn pause(incoming: &mpsc::Receiver<Outgoing>) -> bool {
    match incoming.recv_timeout(RETRY_INTERVAL) {
        Ok(Outgoing::Shutdown(done)) => {
            let _ = done.send(());
            false
        }
        Ok(Outgoing::Command(_)) | Err(mpsc::RecvTimeoutError::Timeout) => true,
        Err(mpsc::RecvTimeoutError::Disconnected) => false,
    }
}

fn wait_for_shutdown(incoming: &mpsc::Receiver<Outgoing>) {
    while let Ok(message) = incoming.recv() {
        if let Outgoing::Shutdown(done) = message {
            let _ = done.send(());
            return;
        }
    }
}
