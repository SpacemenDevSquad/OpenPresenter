use crate::bible::{
    BIBLE_FILE, downloaded, folder_name, read_bible, read_translation, write_bible,
};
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
    assert_eq!(file, folder.join("TST").join(BIBLE_FILE));
    assert!(!folder.join("TST").join("bible.bin.partial").exists());
    assert_eq!(read_bible(&file).expect("reads"), bible);
    assert_eq!(read_translation(&file).expect("reads"), bible.translation);
    let listed = downloaded(&folder);
    assert_eq!(listed, std::slice::from_ref(&bible.translation));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn other_files_are_not_translations() {
    let folder = temporary("damaged");
    std::fs::create_dir_all(folder.join("BAD")).expect("folder");
    std::fs::write(folder.join("BAD").join(BIBLE_FILE), b"OPBIBLE\0\x02\0\0\0").expect("writes");
    assert!(
        read_bible(&folder.join("BAD").join(BIBLE_FILE)).is_err(),
        "another version"
    );
    std::fs::write(folder.join("BAD").join(BIBLE_FILE), b"hello").expect("writes");
    assert!(read_translation(&folder.join("BAD").join(BIBLE_FILE)).is_err());
    assert!(downloaded(&folder).is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn only_plain_names_are_folder_names() {
    assert_eq!(folder_name("eng_kjv"), Some("eng_kjv"));
    assert_eq!(folder_name("BSB"), Some("BSB"));
    for bad in ["", "..", "../x", "a/b", "a b", "é", &"x".repeat(65)] {
        assert_eq!(folder_name(bad), None, "{bad}");
    }
}
