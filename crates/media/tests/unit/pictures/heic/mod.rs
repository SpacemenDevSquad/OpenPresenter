use crate::pictures::heic;
use image::RgbaImage;

#[test]
fn heic_files_are_recognized() {
    let mut heic = vec![0, 0, 0, 24];
    heic.extend_from_slice(b"ftypheic");
    heic.extend_from_slice(&[0; 12]);
    assert!(heic::is_heic(&heic));
    assert!(!heic::is_heic(b"\x89PNG\r\n\x1a\n...."));
}

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/heic")
        .join(name);
    std::fs::read(path).unwrap()
}

const RED: [u8; 3] = [220, 40, 40];
const GREEN: [u8; 3] = [40, 200, 60];
const BLUE: [u8; 3] = [40, 60, 220];
const WHITE: [u8; 3] = [245, 245, 245];

/// Checks the four blocks the made-up pictures hold (red, green / blue,
/// white), a little inside each so blurred edges don't count.
fn assert_blocks(picture: &RgbaImage) {
    let (width, height) = picture.dimensions();
    for (x, y, wanted) in [
        (width / 4, height / 4, RED),
        (width * 3 / 4, height / 4, GREEN),
        (width / 4, height * 3 / 4, BLUE),
        (width * 3 / 4, height * 3 / 4, WHITE),
    ] {
        let found = picture.get_pixel(x, y).0;
        let near = found[..3]
            .iter()
            .zip(wanted)
            .all(|(found, wanted)| found.abs_diff(wanted) <= 12);
        assert!(near, "at ({x}, {y}) {found:?} isn't near {wanted:?}");
        assert_eq!(found[3], 255);
    }
}

#[test]
fn tiled_pictures_are_put_together() {
    let picture = heic::read_here(&fixture("blocks.heic")).unwrap();
    assert_eq!(picture.dimensions(), (1100, 700));
    assert_blocks(&picture);
    // Tile seams: the last column and row are partly cut off.
    assert_blocks(&image::imageops::crop_imm(&picture, 0, 0, 1100, 700).to_image());
}

#[test]
fn single_pictures_and_tall_ones_are_read() {
    let small = heic::read_here(&fixture("small.heic")).unwrap();
    assert_eq!(small.dimensions(), (64, 48));
    assert_blocks(&small);
    let tall = heic::read_here(&fixture("tall.heic")).unwrap();
    assert_eq!(tall.dimensions(), (300, 900));
    assert_blocks(&tall);
}

#[test]
fn heic_pictures_are_read_on_every_system() {
    let picture = heic::read(&fixture("blocks.heic")).unwrap().to_rgba8();
    assert_eq!(picture.dimensions(), (1100, 700));
    assert_blocks(&picture);
}

#[test]
fn damaged_heic_pictures_are_refused() {
    let whole = fixture("blocks.heic");
    assert!(heic::read_here(&whole[..whole.len() - 200]).is_err());
}
