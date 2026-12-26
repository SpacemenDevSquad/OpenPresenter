use super::*;

fn inside_the_dialog(area: &Area, layout: &Layout) {
    assert!(area.left >= 0.0 && area.left + area.width <= WIDTH);
    assert!(area.top >= 0.0 && area.top + area.height <= layout.height);
}

#[test]
fn the_title_text_and_buttons_follow_each_other_down_the_dialog() {
    let layout = Layout::new(22.0, 60.0, &[40.0, 50.0]);
    assert!(layout.icon.top + layout.icon.height <= layout.title.top);
    assert!(layout.title.top + layout.title.height <= layout.text.top);
    for button in &layout.buttons {
        assert!(layout.text.top + layout.text.height <= button.top);
        inside_the_dialog(button, &layout);
    }
}

#[test]
fn more_text_makes_a_taller_dialog() {
    let short = Layout::new(22.0, 20.0, &[30.0]);
    let long = Layout::new(22.0, 200.0, &[30.0]);
    assert!(long.height > short.height);
}

#[test]
fn buttons_that_fit_sit_side_by_side_with_the_first_on_the_right() {
    let layout = Layout::new(22.0, 20.0, &[40.0, 50.0, 60.0]);
    let [first, second, third] = layout.buttons[..] else {
        panic!("three buttons");
    };
    assert_eq!(first.top, second.top);
    assert_eq!(second.top, third.top);
    assert!(second.left + second.width <= first.left);
    assert!(third.left + third.width <= second.left);
}

#[test]
fn buttons_too_wide_for_a_row_stack_with_the_first_on_top() {
    let layout = Layout::new(22.0, 20.0, &[200.0, 200.0, 200.0]);
    let [first, second, third] = layout.buttons[..] else {
        panic!("three buttons");
    };
    assert!(first.top + first.height <= second.top);
    assert!(second.top + second.height <= third.top);
    assert_eq!(first.width, Layout::text_width());
    inside_the_dialog(&third, &layout);
}

#[test]
fn longer_words_make_a_wider_button() {
    let layout = Layout::new(22.0, 20.0, &[150.0, 100.0]);
    assert!(layout.buttons[0].width > layout.buttons[1].width);
    assert!(layout.buttons[0].width > 150.0);
}
