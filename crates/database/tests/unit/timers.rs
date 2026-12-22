use crate::Database;
use model::{Timer, TimerCount};

#[test]
fn timers_are_kept_in_order() {
    let database = Database::open_in_memory().expect("opens");
    let walk_in = Timer {
        name: "Walk-in".into(),
        counts: TimerCount::UntilTime {
            hour: 10,
            minute: 30,
        },
        keep_counting: true,
    };
    let sermon = Timer {
        name: "Sermon".into(),
        counts: TimerCount::Length { seconds: 1800 },
        keep_counting: false,
    };
    let walk_in_id = database.add_timer(&walk_in).expect("adds");
    let sermon_id = database.add_timer(&sermon).expect("adds");
    assert_eq!(
        database.timers().expect("reads"),
        vec![(walk_in_id, walk_in.clone()), (sermon_id, sermon)]
    );

    let longer = Timer {
        counts: TimerCount::Length { seconds: 2400 },
        ..Timer::default()
    };
    database.save_timer(sermon_id, &longer).expect("saves");
    database.delete_timer(walk_in_id).expect("deletes");
    assert_eq!(database.timers().expect("reads"), vec![(sermon_id, longer)]);
}
