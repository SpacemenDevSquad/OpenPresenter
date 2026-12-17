use crate::log_folder::newest;
use crate::purge::purge_in;
use crate::test_support::{test_folder, touch};
use std::fs;

#[test]
fn purging_keeps_the_logs_in_use_and_other_files() {
    let folder = test_folder("purge");
    touch(&folder, "2026-11-27_10-00-00_operator.log", "");
    touch(&folder, "2026-11-27_11-00-00_operator.log", "");
    touch(&folder, "2026-11-27_11-00-00_output.log", "");
    touch(&folder, "2026-11-27_10-30-00_output_crash.txt", "");
    touch(&folder, "operator.running", "");
    let own = folder.join("2026-11-27_11-00-00_operator.log");
    let output = newest(&folder, "_output.log");
    let removed = purge_in(&folder, &[Some(&own), output.as_deref()]).expect("purged");
    assert_eq!(removed, 2);
    assert!(own.exists());
    assert!(folder.join("2026-11-27_11-00-00_output.log").exists());
    assert!(folder.join("operator.running").exists());
    let _ = fs::remove_dir_all(&folder);
}
