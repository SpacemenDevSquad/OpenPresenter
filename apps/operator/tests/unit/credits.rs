use crate::credits::CREDITS;

#[test]
fn every_credit_has_a_name_a_license_and_a_web_link() {
    for (heading, credits) in CREDITS {
        assert!(!heading.is_empty() && !credits.is_empty());
        for credit in *credits {
            assert!(
                !credit.name.is_empty() && !credit.what.is_empty() && !credit.license.is_empty()
            );
            assert!(credit.link.starts_with("https://"), "{}", credit.name);
        }
    }
}
