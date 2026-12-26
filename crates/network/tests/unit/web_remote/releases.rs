use super::*;

/// A made-up list in the shape GitHub gives, newest first.
const LIST: &str = r#"[
  {"tag_name": "v0.4.0", "draft": true, "prerelease": false,
   "assets": [{"name": "openpresenter-remote-web.zip", "browser_download_url": "https://example.com/0.4.0.zip"}]},
  {"tag_name": "v0.3.0-beta.1", "draft": false, "prerelease": true,
   "assets": [{"name": "openpresenter-remote-web.zip", "browser_download_url": "https://example.com/0.3.0-beta.1.zip"}]},
  {"tag_name": "v0.2.1", "draft": false, "prerelease": false,
   "assets": [{"name": "notes.txt", "browser_download_url": "https://example.com/notes.txt"}]},
  {"tag_name": "v0.2.0", "draft": false, "prerelease": false,
   "assets": [{"name": "openpresenter-remote-web.zip.sha256", "browser_download_url": "https://example.com/0.2.0.sha256"},
              {"name": "openpresenter-remote-web.zip", "browser_download_url": "https://example.com/0.2.0.zip"}]}
]"#;

#[test]
fn the_newest_release_with_the_zip_is_chosen_leaving_out_drafts() {
    let stable = newest(LIST.as_bytes(), false).expect("a release");
    assert_eq!(stable.version, "0.2.0");
    assert_eq!(stable.zip_url, "https://example.com/0.2.0.zip");
}

#[test]
fn pre_releases_count_only_when_asked_for() {
    let newest_any = newest(LIST.as_bytes(), true).expect("a release");
    assert_eq!(newest_any.version, "0.3.0-beta.1");
}

#[test]
fn no_release_or_an_odd_answer_is_an_error() {
    assert!(matches!(
        newest(b"[]", true),
        Err(WebRemoteError::NoRelease)
    ));
    assert!(matches!(
        newest(br#"{"message": "API rate limit exceeded"}"#, false),
        Err(WebRemoteError::Network(_))
    ));
    let plain_http = r#"[{"tag_name": "v1.0.0", "assets": [{"name": "openpresenter-remote-web.zip", "browser_download_url": "http://example.com/a.zip"}]}]"#;
    assert!(newest(plain_http.as_bytes(), false).is_err());
}
