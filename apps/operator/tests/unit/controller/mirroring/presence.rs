use super::*;

fn person(id: u64, slide: Option<u64>, last_edit: u64) -> Person {
    Person {
        id,
        name: format!("Person {id}"),
        color: 0,
        slide,
        elements: Vec::new(),
        last_edit,
    }
}

fn ids(people: &[&Person]) -> Vec<u64> {
    people.iter().map(|person| person.id).collect()
}

#[test]
fn a_slide_takes_the_color_of_whoever_there_edited_last() {
    let people = [
        person(0, Some(7), 3),
        person(1, Some(7), 9),
        person(2, Some(8), 12),
    ];
    let (on_it, latest) = on_slide(people.iter().collect(), 7);
    assert_eq!(ids(&on_it), [0, 1]);
    assert_eq!(latest.map(|person| person.id), Some(1));
}

#[test]
fn nobody_on_a_slide_gives_it_no_color() {
    let people = [person(0, Some(8), 3), person(1, None, 9)];
    let (on_it, latest) = on_slide(people.iter().collect(), 7);
    assert!(on_it.is_empty());
    assert!(latest.is_none());
}

#[test]
fn people_who_never_edited_give_the_first_one_s_color() {
    let people = [person(4, Some(7), 0), person(5, Some(7), 0)];
    let (_, latest) = on_slide(people.iter().collect(), 7);
    assert_eq!(latest.map(|person| person.id), Some(4));
}
