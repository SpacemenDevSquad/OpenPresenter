//! Waiting for a display's next refresh off the window thread (ADR-0002).
//!
//! With vsync, taking a surface's next frame buffer blocks until its
//! display refreshes. Done on the window thread, every display then ran at
//! the slowest one's rate. Each surface instead has a small thread that only
//! waits for a buffer, then tells the window thread, which draws into it at
//! once. The thread sleeps while nothing is wanted.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

/// A thread that fetches one frame at a time when asked.
///
/// Generic over the frame so the hand-off can be tested without a GPU.
pub(crate) struct FrameGate<T: Send + 'static> {
    shared: Arc<Shared<T>>,
    thread: Option<JoinHandle<()>>,
}

struct Shared<T> {
    state: Mutex<State<T>>,
    wake: Condvar,
    /// Held while a frame is fetched and stored, and while the surface is
    /// changed: a surface can't be reconfigured while it has a frame out.
    fetching: Mutex<()>,
}

struct State<T> {
    /// A frame is wanted and none is on its way yet.
    wanted: bool,
    /// The thread is fetching one now.
    fetching: bool,
    /// Fetched, and not yet taken by the window thread.
    ready: Option<T>,
    stop: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic on the other side leaves plain flags behind, still usable.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<T: Send + 'static> FrameGate<T> {
    /// Starts the thread. `fetch` gets a frame (it may block until the next
    /// refresh); `ready` is called on the thread each time one is waiting
    /// to be taken.
    pub(crate) fn spawn(
        mut fetch: impl FnMut() -> T + Send + 'static,
        ready: impl Fn() + Send + 'static,
    ) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                wanted: false,
                fetching: false,
                ready: None,
                stop: false,
            }),
            wake: Condvar::new(),
            fetching: Mutex::new(()),
        });
        let thread_shared = shared.clone();
        let thread = std::thread::Builder::new()
            .name("frames".into())
            .spawn(move || {
                let shared = thread_shared;
                loop {
                    {
                        let mut state = lock(&shared.state);
                        while !state.stop && !(state.wanted && state.ready.is_none()) {
                            state = shared
                                .wake
                                .wait(state)
                                .unwrap_or_else(PoisonError::into_inner);
                        }
                        if state.stop {
                            return;
                        }
                        state.wanted = false;
                        state.fetching = true;
                    }
                    {
                        let _fetching = lock(&shared.fetching);
                        let frame = fetch();
                        // Stored before letting go, so a reconfigure that
                        // was waiting finds the frame and drops it first.
                        let mut state = lock(&shared.state);
                        state.fetching = false;
                        state.ready = Some(frame);
                    }
                    ready();
                }
            })?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Asks for a frame. Does nothing if one is already waiting or on its
    /// way: it is drawn with whatever has changed by then.
    pub(crate) fn want(&self) {
        let mut state = lock(&self.shared.state);
        if state.ready.is_none() && !state.fetching && !state.wanted {
            state.wanted = true;
            self.shared.wake.notify_one();
        }
    }

    /// The fetched frame, if one is waiting.
    pub(crate) fn take(&self) -> Option<T> {
        lock(&self.shared.state).ready.take()
    }

    /// Runs `change` with no frame out: waits for a fetch underway, and
    /// drops a frame not yet taken (asking for a new one).
    pub(crate) fn pause<R>(&self, change: impl FnOnce() -> R) -> R {
        let _fetching = lock(&self.shared.fetching);
        let unused = {
            let mut state = lock(&self.shared.state);
            let unused = state.ready.take();
            if unused.is_some() {
                state.wanted = true;
            }
            unused
        };
        drop(unused);
        let result = change();
        self.shared.wake.notify_one();
        result
    }
}

impl<T: Send + 'static> Drop for FrameGate<T> {
    fn drop(&mut self) {
        lock(&self.shared.state).stop = true;
        self.shared.wake.notify_one();
        if let Some(thread) = self.thread.take() {
            // Waits at most for one fetch, which ends at the next refresh
            // (or the system's timeout for a hidden window).
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/gpu/presenter.rs"]
mod tests;
