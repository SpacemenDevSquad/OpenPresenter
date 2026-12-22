use crate::bible::{BIBLE_FILE, read_bible};
use crate::download::download_translation;
use std::time::Instant;

/// Downloads the Berean Standard Bible for real. Set
/// `OPENPRESENTER_NETWORK_TESTS` to run it (it goes online).
#[test]
fn a_real_translation_downloads_and_reads_back_quickly() {
    if std::env::var_os("OPENPRESENTER_NETWORK_TESTS").is_none() {
        return;
    }
    let folder = std::env::temp_dir().join(format!("scripture-real-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut heard = 0;
    let started = Instant::now();
    let translation = download_translation("BSB", &folder, |done, total| {
        heard += 1;
        assert!(total.is_none_or(|total| done <= total));
    })
    .expect("downloads");
    let downloaded = started.elapsed();
    assert_eq!(translation.short_name, "BSB");
    assert!(heard > 10, "progress as it came");
    let file = folder.join("BSB").join(BIBLE_FILE);
    let size = std::fs::metadata(&file).expect("there").len();
    let started = Instant::now();
    let bible = read_bible(&file).expect("reads");
    let read = started.elapsed();
    let verses: usize = bible
        .books
        .iter()
        .flat_map(|book| &book.chapters)
        .map(|chapter| chapter.verses.len())
        .sum();
    println!("downloaded in {downloaded:?}; {size} bytes; read in {read:?}; {verses} verses");
    assert_eq!(bible.books.len(), 66);
    assert!(verses > 31_000);
    let _ = std::fs::remove_dir_all(&folder);
}
