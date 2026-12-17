use crate::crashes::{crashes_in, note_unexpected_end};
use crate::test_support::{test_folder, touch};
use std::fs;

#[test]
fn an_unexpected_end_writes_a_crash_file_with_the_logs_end() {
    let folder = test_folder("unexpected");
    let log: String = (1..=50).map(|line| format!("line {line}\n")).collect();
    touch(&folder, "2026-11-27_10-00-00_operator.log", &log);
    let marker = folder.join("operator.running");
    touch(
        &folder,
        "operator.running",
        "2026-11-27_10-00-00_operator.log",
    );
    note_unexpected_end(&folder, "operator", "1.2.0", &marker);
    let crashes = crashes_in(&folder, None);
    assert_eq!(crashes.len(), 1);
    let report = fs::read_to_string(folder.join(&crashes[0])).expect("readable");
    assert!(report.contains("ended without closing normally"));
    assert!(report.contains("operator 1.2.0"), "names the version");
    assert!(report.contains("line 50"));
    assert!(report.contains("line 11"));
    assert!(!report.contains("line 10\n"), "only the last 40 lines");
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_panic_already_reported_is_not_reported_twice() {
    let folder = test_folder("panicked");
    let marker = folder.join("output.running");
    touch(&folder, "output.running", "");
    touch(&folder, "2026-11-27_10-00-00_output_crash.txt", "panicked");
    note_unexpected_end(&folder, "output", "1.2.0", &marker);
    assert_eq!(crashes_in(&folder, None).len(), 1);
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_normal_end_leaves_nothing_to_report() {
    let folder = test_folder("normal");
    note_unexpected_end(
        &folder,
        "operator",
        "1.2.0",
        &folder.join("operator.running"),
    );
    assert!(crashes_in(&folder, None).is_empty());
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn crashes_since_lists_only_newer_ones_of_both_programs() {
    let folder = test_folder("since");
    touch(&folder, "2026-11-27_10-00-00_operator_crash.txt", "");
    touch(&folder, "2026-11-27_11-00-00_output_crash.txt", "");
    touch(&folder, "2026-11-27_12-00-00_operator_crash.txt", "");
    assert_eq!(crashes_in(&folder, None).len(), 3);
    assert_eq!(
        crashes_in(&folder, Some("2026-11-27_10-00-00_operator_crash.txt")),
        [
            "2026-11-27_11-00-00_output_crash.txt",
            "2026-11-27_12-00-00_operator_crash.txt",
        ]
    );
    let _ = fs::remove_dir_all(&folder);
}
