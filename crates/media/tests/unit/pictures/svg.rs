use crate::pictures::import::import;
use model::ImageKind;

#[test]
fn drawings_stay_svg_without_metadata() {
    let svg = br##"<?xml version="1.0"?>
<!-- Created with an editor -->
<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" width="120" height="80">
  <metadata><author>Someone</author></metadata>
  <rect inkscape:label="Box" width="120" height="80" fill="#ff0000"/>
</svg>"##;
    let stored = import(svg).expect("imports");
    assert_eq!(stored.kind, ImageKind::Svg);
    assert_eq!((stored.width, stored.height), (120, 80));
    let text = String::from_utf8(stored.bytes.clone()).expect("text");
    assert!(text.contains("<svg"));
    for gone in ["metadata", "Someone", "Created with", "inkscape"] {
        assert!(!text.contains(gone), "{gone} is left out: {text}");
    }
}
