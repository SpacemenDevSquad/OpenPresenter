use super::*;

#[test]
fn an_old_engine_that_rejects_us_is_replaced() {
    let start = Instant::now();
    let mut check = VersionCheck::default();
    assert_eq!(check.rejected("0.13.0".into(), start), Verdict::Retry);
    // Still quitting: it may reject or hang up again.
    let soon = start + Duration::from_secs(1);
    assert_eq!(check.rejected("0.13.0".into(), soon), Verdict::Retry);
    for _ in 0..OLD_ENGINE_HANG_UPS + 1 {
        assert_eq!(check.hung_up(soon), Verdict::Retry);
    }
}

#[test]
fn an_engine_we_started_of_another_version_means_a_broken_install() {
    let start = Instant::now();
    let mut check = VersionCheck::default();
    check.rejected("0.13.0".into(), start);
    assert_eq!(
        check.rejected("0.12.0".into(), start + Duration::from_secs(2)),
        Verdict::WrongVersion("0.12.0".into())
    );
}

#[test]
fn an_old_engine_that_will_not_quit_is_reported() {
    let start = Instant::now();
    let mut check = VersionCheck::default();
    check.rejected("0.13.0".into(), start);
    assert_eq!(
        check.rejected("0.13.0".into(), start + REPLACE_TIMEOUT),
        Verdict::WrongVersion("0.13.0".into())
    );
}

#[test]
fn an_engine_that_keeps_hanging_up_is_too_old_to_answer() {
    let now = Instant::now();
    let mut check = VersionCheck::default();
    for _ in 1..OLD_ENGINE_HANG_UPS {
        assert_eq!(check.hung_up(now), Verdict::Retry);
    }
    assert_eq!(check.hung_up(now), Verdict::OldEngine);
}

#[test]
fn a_welcome_forgets_earlier_hang_ups() {
    let now = Instant::now();
    let mut check = VersionCheck::default();
    for _ in 1..OLD_ENGINE_HANG_UPS {
        check.hung_up(now);
    }
    check.welcomed();
    assert_eq!(check.hung_up(now), Verdict::Retry);
}
