use crate::bible::{bible_file, downloaded, plain_id, read_bible, read_translation, write_bible};
use crate::convert::convert;

fn temporary(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("scripture-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn a_translation_is_written_once_and_reads_back_the_same() {
    let folder = temporary("round-trip");
    let bible = convert(include_bytes!("../fixtures/complete.simple.json")).expect("converts");
    let file = write_bible(&folder, &bible).expect("writes");
    assert_eq!(file, folder.join("TST.bin"));
    assert_eq!(bible_file(&folder, "TST"), Some(file.clone()));
    assert!(!folder.join("TST.bin.partial").exists());
    assert_eq!(read_bible(&file).expect("reads"), bible);
    assert_eq!(read_translation(&file).expect("reads"), bible.translation);
    let listed = downloaded(&folder);
    assert_eq!(listed, std::slice::from_ref(&bible.translation));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn other_files_are_not_translations() {
    let folder = temporary("damaged");
    std::fs::create_dir_all(&folder).expect("folder");
    let bad = folder.join("BAD.bin");
    std::fs::write(&bad, b"OPBIBLE\0\x02\0\0\0").expect("writes");
    assert!(read_bible(&bad).is_err(), "another version");
    std::fs::write(&bad, b"hello").expect("writes");
    assert!(read_translation(&bad).is_err());
    // A good translation not ending in .bin (one being written) isn't listed.
    let bible = convert(include_bytes!("../fixtures/complete.simple.json")).expect("converts");
    let written = write_bible(&folder, &bible).expect("writes");
    std::fs::rename(&written, folder.join("TST.bin.partial")).expect("renames");
    assert!(downloaded(&folder).is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn only_plain_ids_name_files() {
    assert_eq!(plain_id("eng_kjv"), Some("eng_kjv"));
    assert_eq!(plain_id("BSB"), Some("BSB"));
    for bad in ["", "..", "../x", "a/b", "a b", "é", &"x".repeat(65)] {
        assert_eq!(plain_id(bad), None, "{bad}");
    }
}
