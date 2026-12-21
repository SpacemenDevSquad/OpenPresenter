use super::delete_unused_fonts;

#[test]
fn only_fonts_nothing_uses_are_deleted() {
    let folder = std::env::temp_dir().join(format!("op-purge-fonts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let bundled = slide_render::bundled_fonts_dir().expect("the fonts folder");
    std::fs::copy(bundled.join("lora/Lora.ttf"), folder.join("Lora.ttf")).expect("copies");
    std::fs::copy(bundled.join("bitter/Bitter.ttf"), folder.join("Bitter.ttf")).expect("copies");
    std::fs::write(folder.join("broken.ttf"), b"not a font").expect("writes");
    std::fs::write(folder.join("notes.txt"), b"notes").expect("writes");

    assert_eq!(delete_unused_fonts(&folder, &["lora".to_string()]), 1);
    assert!(folder.join("Lora.ttf").is_file());
    assert!(!folder.join("Bitter.ttf").exists());
    assert!(
        folder.join("broken.ttf").is_file(),
        "unreadable files are left"
    );
    assert!(folder.join("notes.txt").is_file());
    let _ = std::fs::remove_dir_all(&folder);
}
