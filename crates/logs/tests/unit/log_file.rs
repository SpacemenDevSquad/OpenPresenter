use crate::log_file::{create_log_file, prune};
use crate::log_folder::names_ending;
use crate::test_support::{test_folder, touch};
use std::fs;

#[test]
fn pruning_keeps_the_newest_of_one_program() {
    let folder = test_folder("prune");
    for second in 0..5 {
        touch(
            &folder,
            &format!("2026-11-27_10-00-0{second}_operator.log"),
            "",
        );
    }
    touch(&folder, "2026-11-27_09-00-00_output.log", "");
    prune(&folder, "_operator.log", 2);
    let left = names_ending(&folder, ".log");
    assert_eq!(
        left,
        [
            "2026-11-27_09-00-00_output.log",
            "2026-11-27_10-00-03_operator.log",
            "2026-11-27_10-00-04_operator.log",
        ]
    );
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn log_files_in_the_same_second_get_their_own_names() {
    let folder = test_folder("names");
    let (first, _) = create_log_file(&folder, "output").expect("made");
    let (second, _) = create_log_file(&folder, "output").expect("made");
    assert_ne!(first, second);
    for path in [&first, &second] {
        let name = path
            .file_name()
            .expect("named")
            .to_string_lossy()
            .into_owned();
        assert!(name.ends_with("_output.log"), "{name}");
    }
    let _ = fs::remove_dir_all(&folder);
}
