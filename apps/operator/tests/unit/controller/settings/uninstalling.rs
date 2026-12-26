use super::Removal;
use std::path::Path;

/// Whether a part of `path` is named for OpenPresenter.
fn named_for_openpresenter(path: &Path) -> bool {
    path.components().any(|part| {
        part.as_os_str()
            .to_string_lossy()
            .to_lowercase()
            .contains("openpresenter")
    })
}

#[test]
fn removing_everything_touches_only_openpresenters_own_files() {
    let removal = Removal::everything();
    assert!(!removal.remove.is_empty());
    for path in &removal.remove {
        // A moved library's files sit in a folder of the user's: that
        // folder is only removed if nothing else is left in it.
        let in_users_folder = path
            .parent()
            .is_some_and(|folder| removal.remove_if_empty.iter().any(|kept| kept == folder));
        assert!(
            named_for_openpresenter(path) || in_users_folder,
            "{} isn't OpenPresenter's",
            path.display()
        );
    }
    for folder in [logs::folder(), ::updates::download_folder()]
        .into_iter()
        .flatten()
    {
        assert!(removal.remove.contains(&folder), "{}", folder.display());
    }
}
