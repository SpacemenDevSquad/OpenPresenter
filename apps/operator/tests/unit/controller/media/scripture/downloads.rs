use crate::controller::media::scripture::downloads::download_details;

#[test]
fn the_downloads_bar_says_what_and_how_far() {
    assert_eq!(
        download_details("Berean Standard Bible", 0.456, 0, 1),
        "Downloading Berean Standard Bible  \nProgress: 46%  \nDownloaded: 0 of 1 translation"
    );
    assert!(download_details("KJV", 1.0, 1, 3).ends_with("1 of 3 translations"));
}
