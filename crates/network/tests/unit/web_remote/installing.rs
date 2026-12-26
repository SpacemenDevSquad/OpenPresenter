use super::*;
use std::io::Write;
use zip::write::SimpleFileOptions;

/// A folder of its own for a test, empty.
fn place(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "openpresenter-web-remote-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("makes the folder");
    folder
}

/// A zip holding these files.
fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, contents) in files {
        writer.start_file(*name, options).expect("starts a file");
        writer.write_all(contents.as_bytes()).expect("writes");
    }
    writer.finish().expect("finishes").into_inner()
}

fn remote(version: &str) -> Vec<u8> {
    let version_file = format!(r#"{{"version":"{version}"}}"#);
    zip_of(&[
        ("index.html", "<p>remote</p>"),
        ("version.json", &version_file),
        ("js/main-ABC.js", "run()"),
    ])
}

#[test]
fn a_release_replaces_the_files_that_were_there() {
    let folder = place("replace").join("web-files");
    assert_eq!(installed_version(&folder), None);
    assert_eq!(
        unpack(&remote("0.1.0"), &folder, |_| {}).expect("unpacks"),
        "0.1.0"
    );
    std::fs::write(folder.join("left-over.txt"), "old").expect("writes");
    assert_eq!(
        unpack(&remote("0.2.0"), &folder, |_| {}).expect("unpacks"),
        "0.2.0"
    );
    assert_eq!(installed_version(&folder).as_deref(), Some("0.2.0"));
    assert!(folder.join("js/main-ABC.js").is_file());
    assert!(!folder.join("left-over.txt").exists());
    let leftovers: Vec<_> = std::fs::read_dir(folder.parent().expect("a parent"))
        .expect("lists")
        .collect();
    assert_eq!(leftovers.len(), 1, "only web-files is left beside it");
}

#[test]
fn a_bad_download_leaves_the_old_files_working() {
    let folder = place("bad").join("web-files");
    unpack(&remote("0.1.0"), &folder, |_| {}).expect("unpacks");
    let not_a_remote = zip_of(&[("readme.txt", "hello")]);
    assert!(matches!(
        unpack(&not_a_remote, &folder, |_| {}),
        Err(WebRemoteError::Damaged(_))
    ));
    assert!(matches!(
        unpack(b"not a zip", &folder, |_| {}),
        Err(WebRemoteError::Damaged(_))
    ));
    let escaping = zip_of(&[("index.html", "x"), ("../escaped.txt", "x")]);
    assert!(unpack(&escaping, &folder, |_| {}).is_err());
    assert!(
        !folder
            .parent()
            .expect("a parent")
            .join("escaped.txt")
            .exists()
    );
    assert_eq!(installed_version(&folder).as_deref(), Some("0.1.0"));
}

#[test]
fn unpacking_reports_its_progress_up_to_the_end() {
    let folder = place("progress").join("web-files");
    let mut heard = Vec::new();
    unpack(&remote("0.1.0"), &folder, |done| heard.push(done)).expect("unpacks");
    assert!(heard.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!(heard.first(), Some(&0.0));
    assert_eq!(heard.last(), Some(&1.0));
}

#[test]
fn deleting_removes_the_files_and_is_fine_when_there_are_none() {
    let folder = place("delete").join("web-files");
    unpack(&remote("0.1.0"), &folder, |_| {}).expect("unpacks");
    delete(&folder).expect("deletes");
    assert!(!folder.exists());
    delete(&folder).expect("nothing to delete");
}

/// Downloads the real newest release from GitHub. Only with
/// OPENPRESENTER_WEB_REMOTE_DOWNLOAD set, since it goes online.
#[test]
fn the_newest_release_on_github_downloads_and_unpacks() {
    if std::env::var_os("OPENPRESENTER_WEB_REMOTE_DOWNLOAD").is_none() {
        return;
    }
    let release = crate::web_remote::latest_release(false).expect("a release");
    let folder = place("github").join("web-files");
    let mut heard = Vec::new();
    let version = install(&release, &folder, |step| heard.push(step)).expect("installs");
    assert_eq!(heard.last(), Some(&Progress::Unpacking(1.0)));
    assert_eq!(version, release.version);
    assert_eq!(installed_version(&folder), Some(version));
}

#[test]
fn the_browsers_a_remote_needs_are_read_from_it_and_only_if_sensible() {
    let folder = place("browsers");
    std::fs::write(folder.join("index.html"), "<p>remote</p>").expect("writes");
    std::fs::write(
        folder.join("version.json"),
        r#"{"version":"0.2.0","browsers":{"safari":"14.1","chrome":"90","evil":"<b>","Firefox":"90"}}"#,
    )
    .expect("writes");
    assert_eq!(
        installed_browsers(&folder),
        [
            ("chrome".to_owned(), "90".to_owned()),
            ("safari".to_owned(), "14.1".to_owned())
        ]
    );
    // An older build that doesn't say.
    std::fs::write(folder.join("version.json"), r#"{"version":"0.1.0"}"#).expect("writes");
    assert!(installed_browsers(&folder).is_empty());
    assert_eq!(installed_version(&folder).as_deref(), Some("0.1.0"));
}
