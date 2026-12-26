use super::*;

/// Whether the module at `row`, `column` is dark.
fn dark_at(code: &(usize, Vec<bool>), row: usize, column: usize) -> bool {
    code.1[row * code.0 + column]
}

#[test]
fn the_code_is_square_with_a_light_border_for_scanners() {
    let code = qr_modules("http://192.168.1.20:8543").expect("short enough");
    let (side, modules) = &code;
    assert_eq!(modules.len(), side * side);
    for edge in 0..*side {
        for border in 0..QUIET_ZONE {
            assert!(!dark_at(&code, border, edge), "top");
            assert!(!dark_at(&code, side - 1 - border, edge), "bottom");
            assert!(!dark_at(&code, edge, border), "left");
            assert!(!dark_at(&code, edge, side - 1 - border), "right");
        }
    }
}

#[test]
fn the_corner_squares_sit_just_inside_the_border() {
    let code = qr_modules("http://192.168.1.20:8543").expect("short enough");
    let far = code.0 - 1 - QUIET_ZONE;
    // Three corners start with a dark finder square; the bottom right has
    // none.
    assert!(dark_at(&code, QUIET_ZONE, QUIET_ZONE));
    assert!(dark_at(&code, QUIET_ZONE, far));
    assert!(dark_at(&code, far, QUIET_ZONE));
    // Each finder square has a light ring inside its dark edge.
    assert!(!dark_at(&code, QUIET_ZONE + 1, QUIET_ZONE + 1));
}

#[test]
fn a_longer_address_needs_more_modules() {
    let short = qr_modules("http://10.0.0.2:8543").expect("short enough").0;
    let long = qr_modules(&format!("http://[fe80::1]:8543/{}", "a".repeat(80)))
        .expect("short enough")
        .0;
    assert!(long > short);
}
