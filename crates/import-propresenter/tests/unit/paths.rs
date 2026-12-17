use crate::paths::{url_file_name, url_to_path};
use crate::proto;
use std::path::PathBuf;

#[test]
fn urls_are_decoded() {
    let url = proto::Url {
        absolute_string: "file:///Users/me/My%20Songs/It%27s%20Well.pro".into(),
        relative_path: String::new(),
    };
    assert_eq!(url_file_name(&url).as_deref(), Some("It's Well.pro"));
    assert_eq!(
        url_to_path(&url),
        Some(PathBuf::from("/Users/me/My Songs/It's Well.pro"))
    );
    let windows = proto::Url {
        absolute_string: "file:///C:/Users/me/Song.pro".into(),
        relative_path: String::new(),
    };
    assert_eq!(
        url_to_path(&windows),
        Some(PathBuf::from("C:/Users/me/Song.pro"))
    );
}
