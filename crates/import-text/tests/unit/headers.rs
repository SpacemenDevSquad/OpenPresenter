use crate::headers::{header_name, is_header};

#[test]
fn headers_are_recognized_in_their_usual_forms() {
    for header in [
        "Verse 1",
        "VERSE 2",
        "Chorus",
        "Chorus 2",
        "Pre-Chorus",
        "Bridge:",
        "[Verse 1a]",
        "Tag",
        "Ending",
        "Interlude",
    ] {
        assert!(is_header(header), "{header}");
    }
    for line in [
        "Verses of my heart",
        "Chorus of angels sing",
        "The bridge between",
        "Amazing grace",
    ] {
        assert!(!is_header(line), "{line}");
    }
    assert_eq!(header_name("[Verse 1]:"), "Verse 1");
}
