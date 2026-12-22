use crate::Database;
use crate::designs::DesignKind;
use crate::test_support::database;
use model::Design;

#[test]
fn settings_and_displays() {
    let database = database();
    assert_eq!(database.setting("sidebar").expect("reads"), None);
    database.set_setting("sidebar", "open").expect("saves");
    database.set_setting("sidebar", "closed").expect("saves");
    assert_eq!(
        database.setting("sidebar").expect("reads").as_deref(),
        Some("closed")
    );

    database.add_display("PJ", "Audience").expect("adds");
    database.add_display("TV", "Audience").expect("adds");
    let setup = database.display_setup().expect("reads");
    assert_eq!(setup.labels(), ["PJ", "TV"]);
    assert_eq!(setup.screen_of("TV"), Some("Audience"));
    assert!(database.remove_display("PJ").expect("removes"));
    assert!(!database.remove_display("PJ").expect("removes"));
}

#[test]
fn displays_remember_their_screen_until_it_is_deleted() {
    let database = Database::open_in_memory().expect("opens");
    let front = database
        .add_design(DesignKind::Screen, &Design::new("Front"))
        .expect("adds");
    let lobby = database
        .add_design(DesignKind::Screen, &Design::new("Lobby"))
        .expect("adds");
    assert_eq!(
        database.design_names(DesignKind::Screen).expect("reads"),
        [(front, "Front".to_string()), (lobby, "Lobby".to_string())]
    );
    database
        .set_display_screen("Projector", Some(front))
        .expect("sets");
    database
        .set_display_screen("TV", Some(lobby))
        .expect("sets");
    database
        .set_display_screen("Projector", Some(lobby))
        .expect("changes");
    let screens = database.display_screens().expect("reads");
    assert_eq!(screens.get("Projector"), Some(&lobby));
    // Back to the default look.
    database.set_display_screen("TV", None).expect("clears");
    assert_eq!(database.display_screens().expect("reads").get("TV"), None);
    // A screen keeps its Hide slide settings, by kind and by class.
    let mut back = Design::new("Back");
    back.hide_slide = true;
    back.hidden_kinds.text = false;
    back.hidden_kinds.live_inputs = false;
    back.hide_by_class = true;
    back.hidden_classes = vec!["lower third".into()];
    let back_id = database
        .add_design(DesignKind::Screen, &back)
        .expect("adds");
    assert!(
        database
            .designs(DesignKind::Screen)
            .expect("reads")
            .iter()
            .any(|(id, design)| *id == back_id
                && design.hide_slide
                && !design.hidden_kinds.text
                && !design.hidden_kinds.live_inputs
                && design.hidden_kinds.images
                && design.hide_by_class
                && design.hidden_classes == ["lower third"])
    );
    // Deleting a screen puts its displays back on the default look.
    database
        .delete_design(DesignKind::Screen, lobby)
        .expect("deletes");
    assert!(database.display_screens().expect("reads").is_empty());
}
