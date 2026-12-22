use super::write_font;
use presentation_file::PackedFont;

#[test]
fn a_font_keeps_its_name_and_a_second_one_gets_a_number() {
    let folder = std::env::temp_dir().join(format!("op-fonts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let font = |bytes: &[u8]| PackedFont {
        name: "Made Up Sans.ttf".into(),
        bytes: bytes.to_vec(),
    };
    write_font(&folder, &font(b"first")).expect("writes");
    write_font(&folder, &font(b"second")).expect("writes");
    assert_eq!(
        std::fs::read(folder.join("Made Up Sans.ttf")).expect("is there"),
        b"first"
    );
    assert_eq!(
        std::fs::read(folder.join("Made Up Sans 2.ttf")).expect("is there"),
        b"second"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_name_never_leads_out_of_the_folder() {
    let folder = std::env::temp_dir().join(format!("op-fonts-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let font = PackedFont {
        name: "../../escape.otf".into(),
        bytes: b"font".to_vec(),
    };
    write_font(&folder, &font).expect("writes");
    assert!(folder.join("escape.otf").is_file());
    let _ = std::fs::remove_dir_all(&folder);
}
