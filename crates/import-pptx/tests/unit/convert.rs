use crate::convert::libre_office::file_url;
use crate::convert::temp_folder::{FOLDER_PREFIX, LEFTOVER_AGE, TempFolder, remove_leftovers};
use std::path::Path;

#[test]
fn file_urls_escape_spaces_and_odd_characters() {
    assert_eq!(
        file_url(Path::new("/tmp/My Slides/profile")),
        "file:///tmp/My%20Slides/profile"
    );
    assert_eq!(
        file_url(Path::new("C:\\Users\\Pat\\profile")),
        "file:///C:/Users/Pat/profile"
    );
}

#[test]
fn leftover_folders_are_removed_but_nothing_else() {
    let parent =
        std::env::temp_dir().join(format!("openpresenter-leftovers-{}", std::process::id()));
    let leftover = parent.join(format!("{FOLDER_PREFIX}1-2"));
    let other = parent.join("someone-elses-folder");
    std::fs::create_dir_all(leftover.join("profile")).expect("makes a folder");
    std::fs::create_dir_all(&other).expect("makes a folder");
    std::fs::write(leftover.join("~$slides.pdf"), b"pdf").expect("writes");
    // Young folders are kept (an import may be running).
    remove_leftovers(&parent, LEFTOVER_AGE);
    assert!(leftover.exists());
    // Old ones go; other folders stay.
    remove_leftovers(&parent, std::time::Duration::ZERO);
    assert!(!leftover.exists());
    assert!(other.exists());
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn temporary_folders_are_removed() {
    let folder = TempFolder::new().expect("makes a folder");
    let path = folder.path().to_path_buf();
    std::fs::write(path.join("file"), b"x").expect("writes");
    drop(folder);
    assert!(!path.exists());
}
