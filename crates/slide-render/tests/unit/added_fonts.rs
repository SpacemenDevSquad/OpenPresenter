use super::{AddedFonts, font_files_in, load_files};
use cosmic_text::fontdb;

#[test]
fn only_font_files_are_listed() {
    let folder = std::env::temp_dir().join(format!("op-added-fonts-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    for name in ["b.otf", "a.TTF", "c.ttc", "notes.txt", ".DS_Store"] {
        std::fs::write(folder.join(name), b"x").expect("writes");
    }
    let names: Vec<String> = font_files_in(&folder)
        .iter()
        .filter_map(|file| Some(file.file_name()?.to_string_lossy().into_owned()))
        .collect();
    assert_eq!(names, ["a.TTF", "b.otf", "c.ttc"]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_deleted_font_is_forgotten() {
    let folder = std::env::temp_dir().join(format!("op-forget-fonts-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let bundled = crate::bundled_fonts_dir().expect("the fonts folder");
    let file = folder.join("Lora.ttf");
    std::fs::copy(bundled.join("lora/Lora.ttf"), &file).expect("copies");
    let mut database = fontdb::Database::new();
    assert!(load_files(&mut database, std::slice::from_ref(&file)));
    let mut added = AddedFonts::default();
    added.loaded.insert(file.clone());
    added.forget_removed(&mut database);
    assert!(!database.is_empty(), "a font still there stays");
    std::fs::remove_file(&file).expect("deletes");
    added.forget_removed(&mut database);
    assert_eq!(database.len(), 0);
    assert!(added.loaded.is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}
