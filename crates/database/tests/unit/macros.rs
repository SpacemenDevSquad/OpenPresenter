use crate::Database;

#[test]
fn macros_are_kept_in_order_with_their_blocks() {
    let database = Database::open_in_memory().expect("opens");
    let mut first = model::Macro {
        name: "Walk-in".into(),
        stacks: vec![model::BlockStack {
            x: 10,
            y: -20,
            blocks: vec![
                model::Block::WhenMacroRuns,
                model::Block::Forward { slides: 2.into() },
                model::Block::Repeat {
                    times: 3.into(),
                    body: vec![model::Block::BlackDisplay {
                        display: "SHARP DLP PJ".into(),
                    }],
                },
            ],
        }],
        ..model::Macro::default()
    };
    let first_id = database.add_macro(&first).expect("adds");
    let second_id = database
        .add_macro(&model::Macro {
            name: "Clear".into(),
            ..model::Macro::default()
        })
        .expect("adds");
    let listed = database.macros().expect("reads");
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0], (first_id, first.clone()));
    assert_eq!(listed[1].0, second_id);
    first.name = "Walk-in music".into();
    first.stacks[0]
        .blocks
        .push(model::Block::Wait { tenths: 15.into() });
    first.symbol = model::MacroSymbol::Music;
    first.pinned = true;
    first.hotkey = Some("control+alt+Digit1".into());
    database.save_macro(first_id, &first).expect("saves");
    assert_eq!(database.macros().expect("reads")[0].1, first);
    database.delete_macro(first_id).expect("deletes");
    assert_eq!(database.macros().expect("reads").len(), 1);
}
