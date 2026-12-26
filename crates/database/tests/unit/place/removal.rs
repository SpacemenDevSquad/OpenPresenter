use crate::paths::{FILE_NAME, MEDIA_FOLDER};
use crate::place::test_support::{TestFolder, make_library};

#[test]
fn a_library_in_the_settings_folder_goes_with_it() {
    let test = TestFolder::new("removal-default");
    let place = test.place();
    let files = place.own_files();
    assert_eq!(files.remove, [place.default_folder().to_path_buf()]);
    assert!(files.remove_if_empty.is_empty());
}

#[test]
fn a_moved_library_leaves_the_other_files_in_its_folder() {
    let test = TestFolder::new("removal-chosen");
    let place = test.place();
    let documents = test.0.join("Documents");
    make_library(&documents, "moved", &['a']);
    std::fs::write(documents.join("letter.txt"), "mine").expect("writes");
    place.choose(&documents).expect("chooses");

    let files = place.own_files();
    assert!(files.remove.contains(&place.default_folder().to_path_buf()));
    assert!(files.remove.contains(&documents.join(FILE_NAME)));
    assert!(files.remove.contains(&documents.join(MEDIA_FOLDER)));
    assert!(!files.remove.contains(&documents), "not the folder itself");
    assert!(!files.remove.contains(&documents.join("letter.txt")));
    assert_eq!(files.remove_if_empty, [documents]);
}
