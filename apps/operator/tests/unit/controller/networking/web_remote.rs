use super::*;

#[test]
fn every_problem_says_what_to_do_about_it_differently() {
    let problems = [
        fetch_problem(&WebRemoteError::Network("offline".into())),
        fetch_problem(&WebRemoteError::NoRelease),
        fetch_problem(&WebRemoteError::Damaged("not a zip".into())),
        fetch_problem(&WebRemoteError::Files(std::io::Error::other("disk full"))),
    ];
    for (index, problem) in problems.iter().enumerate() {
        assert!(!problem.is_empty());
        assert!(!problems[..index].contains(problem));
    }
    assert!(problems[3].contains("disk full"));
}

#[test]
fn the_bar_fills_steadily_from_downloading_through_unpacking() {
    let steps = [
        Progress::Downloading(0.0),
        Progress::Downloading(0.5),
        Progress::Downloading(1.0),
        Progress::Unpacking(0.0),
        Progress::Unpacking(1.0),
    ];
    let filled: Vec<f32> = steps.into_iter().map(bar_progress).collect();
    assert!(filled.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!(filled.first(), Some(&0.0));
    assert_eq!(filled.last(), Some(&1.0));
}

#[test]
fn the_browsers_the_web_remote_needs_are_listed_in_a_sentence() {
    let browser = |name: &str, version: &str| (name.to_owned(), version.to_owned());
    assert_eq!(
        works_in(&[
            browser("chrome", "90"),
            browser("firefox", "90"),
            browser("safari", "14.1")
        ]),
        "Works in Chrome 90+, Firefox 90+ and Safari 14.1+"
    );
    assert_eq!(works_in(&[browser("safari", "15")]), "Works in Safari 15+");
    assert_eq!(works_in(&[]), "");
}
