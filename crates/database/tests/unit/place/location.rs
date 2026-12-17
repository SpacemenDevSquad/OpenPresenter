use super::LIBRARY_FOLDER;
use crate::place::test_support::{TestFolder, make_library};

#[test]
fn the_library_is_in_the_settings_folder_until_another_is_chosen() {
    let test = TestFolder::new("location");
    let place = test.place();
    assert_eq!(place.folder(), place.default_folder());
    assert_eq!(place.missing_folder(), None);

    let drive = test.0.join("Drive é").join(LIBRARY_FOLDER);
    place.choose(&drive).expect("chooses");
    assert_eq!(place.folder(), drive);
    assert_eq!(place.missing_folder(), Some(drive.clone()), "not there yet");
    make_library(&drive, "here", &[]);
    assert_eq!(place.missing_folder(), None);

    place.choose(place.default_folder()).expect("resets");
    assert_eq!(place.chosen_folder(), None);
    place.choose(place.default_folder()).expect("twice is fine");
}

#[test]
fn a_picked_folder_gets_a_folder_for_the_library_unless_it_is_one() {
    let test = TestFolder::new("picked");
    let place = test.place();
    let picked = test.0.join("Documents");
    let own = picked.join(LIBRARY_FOLDER);
    assert_eq!(place.library_folder_in(&picked), own);
    assert_eq!(place.library_folder_in(&own), own);
    assert_eq!(
        place.library_folder_in(place.default_folder()),
        place.default_folder()
    );
    let renamed = test.0.join("Our songs");
    make_library(&renamed, "songs", &[]);
    assert_eq!(place.library_folder_in(&renamed), renamed);
}
