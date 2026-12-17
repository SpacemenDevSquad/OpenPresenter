use crate::commands::list::COMMANDS;

#[test]
fn every_command_has_a_unique_id_and_readable_defaults() {
    for (index, command) in COMMANDS.iter().enumerate() {
        assert!(
            COMMANDS[..index].iter().all(|other| other.id != command.id),
            "{} twice",
            command.id
        );
        for text in [command.mac, command.other].into_iter().flatten() {
            assert!(
                crate::hotkeys::parse(text).is_some(),
                "{}: {text}",
                command.id
            );
        }
    }
}
