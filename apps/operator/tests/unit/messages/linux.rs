use super::*;
use crate::messages::two;
use std::rc::Rc;

fn window() -> AppWindow {
    i_slint_backend_testing::init_no_event_loop();
    AppWindow::new().expect("the UI loads")
}

#[test]
fn messages_show_one_at_a_time_and_each_gets_its_own_answer() {
    let ui = window();
    watch(&ui);
    let answers = Rc::new(RefCell::new(Vec::new()));
    for title in ["First", "Second"] {
        let heard = answers.clone();
        let message = Message::new(Level::Warning, title, "").with_buttons(two("Do It", "Cancel"));
        show(
            message,
            Box::new(move |answer| heard.borrow_mut().push((title, answer))),
        );
    }
    let dialog = ui.global::<MessageDialog>();
    assert!(dialog.get_open());
    assert_eq!(dialog.get_title(), "First");
    dialog.invoke_answer(0);
    assert_eq!(dialog.get_title(), "Second");
    assert!(dialog.get_open());
    dialog.invoke_answer(1);
    assert!(!dialog.get_open());
    assert_eq!(
        *answers.borrow(),
        [("First", Answer::First), ("Second", Answer::Second)]
    );
}

#[test]
fn a_message_asked_while_answering_waits_for_the_answer_to_finish() {
    let ui = window();
    watch(&ui);
    let shown = Rc::new(RefCell::new(Vec::new()));
    let heard = shown.clone();
    show(
        Message::new(Level::Information, "Saved", ""),
        Box::new(move |_| {
            let heard = heard.clone();
            show(
                Message::new(Level::Error, "Then this", ""),
                Box::new(move |answer| heard.borrow_mut().push(answer)),
            );
        }),
    );
    let dialog = ui.global::<MessageDialog>();
    dialog.invoke_answer(0);
    assert_eq!(dialog.get_title(), "Then this");
    assert!(dialog.get_warning());
    dialog.invoke_answer(0);
    assert_eq!(*shown.borrow(), [Answer::First]);
}
