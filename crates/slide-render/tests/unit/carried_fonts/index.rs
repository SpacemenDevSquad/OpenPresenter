use super::{font_file_families, missing_families};

fn bundled(file: &str) -> Vec<u8> {
    let folder = crate::bundled_fonts_dir().expect("the fonts folder");
    std::fs::read(folder.join(file)).expect("reads")
}

#[test]
fn a_font_file_names_its_families() {
    assert_eq!(font_file_families(&bundled("lora/Lora.ttf")), ["Lora"]);
    assert!(font_file_families(b"not a font").is_empty());
}

#[test]
fn a_bundled_font_is_never_missing() {
    assert!(missing_families(&bundled("bitter/Bitter.ttf")).is_empty());
}
