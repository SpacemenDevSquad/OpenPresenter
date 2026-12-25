use super::{BUNDLED_FAMILIES, bundled_files_of};

#[test]
fn every_bundled_family_has_its_own_files() {
    for family in BUNDLED_FAMILIES {
        let files = bundled_files_of(family);
        assert!(!files.is_empty(), "{family}");
        assert!(files.iter().all(|file| file.is_file()), "{family}");
        // Each file holds that family, and no other family's files came along.
        for file in &files {
            let bytes = std::fs::read(file).expect("readable");
            assert_eq!(
                crate::font_file_families(&bytes),
                [family.to_string()],
                "{file:?}"
            );
        }
    }
    assert_eq!(bundled_files_of("noto sans"), bundled_files_of("Noto Sans"));
    assert!(bundled_files_of("Comic Sans MS").is_empty());
}
