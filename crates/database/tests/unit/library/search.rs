use crate::Database;
use crate::library::categories::CategoryFilter;
use crate::library::decks::{Added, OnSameTitle};
use crate::test_support::{database, deck, titles};
use model::{DeckInfo, LibraryDeck, Slide, SlideSize};
use std::path::PathBuf;

#[test]
fn full_text_search_is_available() {
    // The bundled SQLite must include FTS5 (ADR-0004).
    let database = database();
    let options: Vec<String> = database
        .connection
        .prepare("PRAGMA compile_options")
        .expect("prepares")
        .query_map([], |row| row.get(0))
        .expect("queries")
        .collect::<Result<_, _>>()
        .expect("reads");
    assert!(
        options.iter().any(|option| option == "ENABLE_FTS5"),
        "{options:?}"
    );
}

#[test]
fn search_matches_word_starts_in_titles_and_lyrics_titles_first() {
    let database = database();
    for (title, lyrics) in [
        ("Amazing Grace", "how sweet the sound"),
        ("How Great Thou Art", "o lord my god"),
        ("Graceful", "nothing amazing here"),
    ] {
        database
            .add_deck(&deck(title, None, &[lyrics]), OnSameTitle::Skip)
            .expect("adds");
    }
    let found = database
        .search("amaz", CategoryFilter::All)
        .expect("searches");
    assert_eq!(
        titles(&found),
        ["Amazing Grace", "Graceful"],
        "title match first"
    );
    let found = database
        .search("amaz gra", CategoryFilter::All)
        .expect("searches");
    assert_eq!(titles(&found)[0], "Amazing Grace");
    let found = database
        .search("sweet sound", CategoryFilter::All)
        .expect("searches");
    assert_eq!(titles(&found), ["Amazing Grace"]);
    assert!(
        database
            .search("zzz", CategoryFilter::All)
            .expect("searches")
            .is_empty()
    );
}

#[test]
fn search_survives_punctuation_and_fts_syntax() {
    let database = database();
    database
        .add_deck(
            &deck("It's Well", None, &["peace like a river"]),
            OnSameTitle::Skip,
        )
        .expect("adds");
    for query in ["it's", "\"", "AND OR NOT", "*", "peace -river", "(well"] {
        database
            .search(query, CategoryFilter::All)
            .unwrap_or_else(|error| panic!("{query:?}: {error}"));
    }
    assert_eq!(
        titles(
            &database
                .search("it's", CategoryFilter::All)
                .expect("searches")
        ),
        ["It's Well"]
    );
}

#[test]
fn export_contains_every_category_and_deck() {
    let database = database();
    database.category_named("Empty").expect("creates");
    let hymn = deck("Hymn", Some("Hymns"), &["a"]);
    database.add_deck(&hymn, OnSameTitle::Skip).expect("adds");
    let library = database.export_library().expect("exports");
    assert_eq!(library.categories, ["Empty", "Hymns"]);
    assert_eq!(library.decks, vec![hymn]);
}

/// Builds a 1,000-deck library and times searches ("search
/// results update as you type with no visible lag"). Run by hand:
/// `OPENPRESENTER_BENCH_DB=/path/to/openpresenter.db cargo test -p
/// database --release -- --ignored --nocapture benchmark`.
#[test]
#[ignore = "benchmark; run by hand"]
fn benchmark_a_thousand_decks() {
    let path = std::env::var_os("OPENPRESENTER_BENCH_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("openpresenter-bench.db"));
    let _ = std::fs::remove_file(&path);
    let database = Database::open(&path).expect("opens");
    let words = [
        "grace",
        "glory",
        "holy",
        "lord",
        "praise",
        "amazing",
        "mercy",
        "love",
        "light",
        "king",
        "faithful",
        "hallelujah",
        "savior",
        "shepherd",
        "river",
        "mountain",
        "cross",
        "hope",
        "peace",
        "joy",
        "deck",
        "heart",
        "soul",
        "forever",
        "great",
        "wonderful",
    ];
    let categories = [
        "Hymns",
        "Contemporary",
        "Christmas",
        "Communion",
        "Pastor notes",
    ];
    let started = std::time::Instant::now();
    database
        .in_transaction(|database| {
            for number in 0..1000_usize {
                let word = |offset: usize| words[(number * 7 + offset * 13) % words.len()];
                let title = format!("{} {} {number}", word(0), word(1));
                let slides = (0..6)
                    .map(|slide| {
                        Slide::from_text(
                            (0..4)
                                .map(|line| {
                                    format!(
                                        "{} {} {} {}",
                                        word(slide + line),
                                        word(slide * 3 + line),
                                        word(line + 5),
                                        word(slide + 9)
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join("\n"),
                            SlideSize::default(),
                        )
                    })
                    .collect();
                database.add_deck(
                    &LibraryDeck {
                        title,
                        category: Some(categories[number % categories.len()].to_string()),
                        slide_size: SlideSize::default(),
                        slides,
                        transition: model::Transition::default(),
                        info: DeckInfo::default(),
                    },
                    OnSameTitle::KeepBoth,
                )?;
            }
            Ok(())
        })
        .expect("fills");
    println!("filled 1000 decks in {:?}", started.elapsed());
    let started = std::time::Instant::now();
    let reopened = Database::open(&path).expect("reopens");
    println!("opened in {:?}", started.elapsed());
    for query in ["", "g", "gr", "gra", "grace", "grace glo", "holy river 7"] {
        let started = std::time::Instant::now();
        let results = reopened
            .search(query, CategoryFilter::All)
            .expect("searches");
        println!(
            "search {query:?}: {} results in {:?}",
            results.len(),
            started.elapsed()
        );
    }
    println!("database at {}", path.display());
}

#[test]
fn edited_slides_are_saved_and_searchable() {
    let database = database();
    let Added::New(id) = database
        .add_deck(&deck("Deck", None, &["old words"]), OnSameTitle::Skip)
        .expect("adds")
    else {
        panic!("should be new");
    };
    let mut slide = Slide::from_text("brand new words", SlideSize::STANDARD);
    if let model::Element::Text(text_box) = &mut slide.elements[0] {
        text_box.style.weight = 700;
    }
    database
        .save_deck(
            id,
            &LibraryDeck {
                title: "Ignored".into(),
                category: None,
                slide_size: SlideSize::STANDARD,
                slides: vec![slide.clone()],
                transition: model::Transition {
                    kind: model::TransitionKind::Card,
                    duration_ms: 800,
                    direction: model::Direction::Up,
                },
                info: DeckInfo {
                    author: "John Newton".into(),
                    copyright: "Public Domain".into(),
                    ccli_number: Some(22025),
                },
            },
        )
        .expect("saves");
    let stored = database.deck(id).expect("reads").expect("exists");
    assert_eq!(stored.slide_size, SlideSize::STANDARD);
    assert_eq!(stored.transition.kind, model::TransitionKind::Card);
    assert_eq!(stored.transition.duration_ms, 800);
    assert_eq!(stored.transition.direction, model::Direction::Up);
    assert_eq!(stored.info.author, "John Newton");
    assert_eq!(stored.info.ccli_number, Some(22025));
    assert_eq!(stored.title, "Deck", "the title isn't changed");
    assert_eq!(stored.slides, vec![slide]);
    assert_eq!(
        titles(
            &database
                .search("brand", CategoryFilter::All)
                .expect("searches")
        ),
        ["Deck"]
    );
    assert!(
        database
            .search("old", CategoryFilter::All)
            .expect("searches")
            .is_empty()
    );
}
