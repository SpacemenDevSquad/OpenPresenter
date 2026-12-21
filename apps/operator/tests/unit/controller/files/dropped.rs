use crate::controller::files::dropped::{Dropped, kind_of};
use std::path::Path;

#[test]
fn dropped_files_are_told_apart_by_extension() {
    assert_eq!(kind_of(Path::new("Amazing Grace.pro")), Dropped::Song);
    assert_eq!(kind_of(Path::new("SONG.PRO")), Dropped::Song);
    assert_eq!(
        kind_of(Path::new("Sunday.proplaylist")),
        Dropped::ProPresenterPlaylist
    );
    assert_eq!(kind_of(Path::new("Sunday.opp")), Dropped::Presentation);
    assert_eq!(kind_of(Path::new("Sunday.opb")), Dropped::Presentation);
    assert_eq!(kind_of(Path::new("Walk-in.mp3")), Dropped::Audio);
    assert_eq!(kind_of(Path::new("Intro.MOV")), Dropped::Video);
    assert_eq!(kind_of(Path::new("lyrics.txt")), Dropped::Text);
    assert_eq!(kind_of(Path::new("Amazing Grace.opd")), Dropped::Deck);
    assert_eq!(kind_of(Path::new("Church.OPLIB")), Dropped::Library);
    assert_eq!(kind_of(Path::new("Walk-in.opm")), Dropped::Macro);
    assert_eq!(kind_of(Path::new("photo.jpg")), Dropped::Picture);
    assert_eq!(kind_of(Path::new("logo.SVG")), Dropped::Picture);
    assert_eq!(kind_of(Path::new("notes.docx")), Dropped::Other);
    assert_eq!(kind_of(&std::env::temp_dir()), Dropped::Folder);
}
