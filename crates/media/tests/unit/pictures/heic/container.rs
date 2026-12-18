use super::layout;
use crate::pictures::heic::pixels::{Colors, Turn};

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/heic")
        .join(name);
    std::fs::read(path).unwrap()
}

#[test]
fn a_tiled_picture_lists_its_tiles_row_by_row() {
    let found = layout(&fixture("blocks.heic")).unwrap();
    assert_eq!((found.width, found.height), (1100, 700));
    assert_eq!((found.tile_width, found.tile_height), (512, 512));
    assert_eq!(found.columns, 3);
    assert_eq!(found.tiles.len(), 6);
    assert!(found.tiles.iter().all(|tile| !tile.is_empty()));
    assert!(!found.codec.is_empty());
    assert_eq!(
        found.colors,
        Some(Colors {
            matrix: 6,
            full_range: true
        })
    );
    // sips writes a turn of nothing.
    assert_eq!(found.turns, [Turn::Rotate(0)]);
}

#[test]
fn a_single_picture_is_one_tile() {
    let found = layout(&fixture("small.heic")).unwrap();
    assert_eq!((found.width, found.height), (64, 48));
    assert_eq!(found.columns, 1);
    assert_eq!(found.tiles.len(), 1);
}

#[test]
fn damaged_files_are_refused() {
    let whole = fixture("blocks.heic");
    assert!(layout(&whole[..whole.len() / 3]).is_err());
    assert!(layout(b"not a picture at all").is_err());
}
