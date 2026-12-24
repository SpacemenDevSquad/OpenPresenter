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
