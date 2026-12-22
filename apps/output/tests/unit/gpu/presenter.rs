use crate::gpu::presenter::FrameGate;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Barrier};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(5);

/// A gate whose frames count up, with a channel that hears each one ready.
fn counting_gate() -> (FrameGate<u32>, mpsc::Receiver<()>, Arc<AtomicU32>) {
    let fetched = Arc::new(AtomicU32::new(0));
    let counter = fetched.clone();
    let (sender, receiver) = mpsc::channel();
    let gate = FrameGate::spawn(
        move || counter.fetch_add(1, Ordering::SeqCst) + 1,
        move || {
            let _ = sender.send(());
        },
    )
    .expect("thread starts");
    (gate, receiver, fetched)
}

#[test]
fn nothing_is_fetched_until_a_frame_is_wanted() {
    let (gate, ready, fetched) = counting_gate();
    assert!(ready.recv_timeout(Duration::from_millis(100)).is_err());
    assert_eq!(fetched.load(Ordering::SeqCst), 0);
    assert_eq!(gate.take(), None);
}

#[test]
fn a_wanted_frame_is_fetched_once_and_handed_over() {
    let (gate, ready, fetched) = counting_gate();
    gate.want();
    ready.recv_timeout(WAIT).expect("frame ready");
    // Asking again while one waits to be taken fetches no second one.
    gate.want();
    assert!(ready.recv_timeout(Duration::from_millis(100)).is_err());
    assert_eq!(gate.take(), Some(1));
    assert_eq!(gate.take(), None);
    gate.want();
    ready.recv_timeout(WAIT).expect("next frame ready");
    assert_eq!(gate.take(), Some(2));
    assert_eq!(fetched.load(Ordering::SeqCst), 2);
}

#[test]
fn a_change_drops_the_untaken_frame_and_fetches_a_new_one() {
    let (gate, ready, _) = counting_gate();
    gate.want();
    ready.recv_timeout(WAIT).expect("frame ready");
    let changed = gate.pause(|| "reconfigured");
    assert_eq!(changed, "reconfigured");
    ready.recv_timeout(WAIT).expect("a fresh frame");
    assert_eq!(gate.take(), Some(2));
}

#[test]
fn a_change_waits_for_a_fetch_underway() {
    // The fetch blocks (like waiting for a refresh) until the test lets it.
    let fetching = Arc::new(Barrier::new(2));
    let release = Arc::new(Barrier::new(2));
    let (fetch_started, fetch_release) = (fetching.clone(), release.clone());
    let (sender, ready) = mpsc::channel();
    let gate = FrameGate::spawn(
        move || {
            fetch_started.wait();
            fetch_release.wait();
            7
        },
        move || {
            let _ = sender.send(());
        },
    )
    .expect("thread starts");
    gate.want();
    fetching.wait();
    let gate = Arc::new(gate);
    let pausing = gate.clone();
    let (paused_sender, paused) = mpsc::channel();
    let pauser = std::thread::spawn(move || {
        pausing.pause(|| {
            let _ = paused_sender.send(());
        });
    });
    // Still fetching: the change must not run yet.
    assert!(paused.recv_timeout(Duration::from_millis(100)).is_err());
    release.wait();
    paused
        .recv_timeout(WAIT)
        .expect("change ran after the fetch");
    pauser.join().expect("pauser finished");
    // The frame fetched before the change was dropped, and a new one asked
    // for; let it through.
    ready.recv_timeout(WAIT).expect("first frame announced");
    fetching.wait();
    release.wait();
    ready.recv_timeout(WAIT).expect("fresh frame announced");
    assert_eq!(gate.take(), Some(7));
}

#[test]
fn dropping_the_gate_stops_its_thread() {
    let (gate, _ready, _) = counting_gate();
    drop(gate);
}

#[test]
fn a_dropped_gate_has_let_go_of_what_it_fetched_with() {
    // Regression: closing a pop-out preview froze the output engine. The
    // frame thread let go of the surface (and with it the window) last,
    // and on macOS that waits for the window thread, which was waiting
    // for the frame thread to stop.
    let surface = Arc::new(());
    let held = surface.clone();
    let gate = FrameGate::spawn(
        move || {
            let _ = &held;
            0
        },
        || {},
    )
    .expect("thread starts");
    gate.want();
    drop(gate);
    assert_eq!(
        Arc::strong_count(&surface),
        1,
        "only the window thread's copy is left"
    );
}
