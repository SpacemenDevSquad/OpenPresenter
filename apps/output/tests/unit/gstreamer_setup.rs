use super::*;

/// Many lists at once, as when the sound and live input lists refresh
/// together. Lists made through a device monitor freed part of its list
/// twice on Linux with GStreamer 1.28 and aborted the tests.
#[test]
fn devices_can_be_listed_from_many_threads_at_once() {
    if init().is_err() {
        return;
    }
    let threads: Vec<_> = (0..8)
        .map(|thread| {
            std::thread::spawn(move || {
                let class = if thread % 2 == 0 {
                    "Audio/Sink"
                } else {
                    "Audio/Source"
                };
                for _ in 0..3 {
                    let _ = devices_of(class);
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("lists without panicking");
    }
}
