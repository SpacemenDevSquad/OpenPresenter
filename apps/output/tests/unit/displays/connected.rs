use crate::displays::connected::make_labels;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn unique_names_are_kept() {
    assert_eq!(
        make_labels(&names(&["Built-in Retina Display", "EPSON PJ"])),
        ["Built-in Retina Display", "EPSON PJ"]
    );
}

#[test]
fn repeated_names_are_numbered_in_order() {
    assert_eq!(
        make_labels(&names(&["LG TV", "EPSON PJ", "LG TV", "LG TV"])),
        ["LG TV", "EPSON PJ", "LG TV #2", "LG TV #3"]
    );
}
