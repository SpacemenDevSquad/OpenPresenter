use super::*;

#[test]
fn paired_mirrors_read_back_as_written() {
    let devices = vec![
        PairedMirror {
            key: "a1b2".into(),
            name: "Sound Booth".into(),
        },
        PairedMirror {
            key: "c3d4".into(),
            name: "Lobby iMac".into(),
        },
    ];
    assert_eq!(read_devices(&write_devices(&devices)), devices);
}

#[test]
fn a_name_cannot_break_the_list() {
    let devices = vec![PairedMirror {
        key: "a1b2".into(),
        name: "Sound\tBooth\nTwo".into(),
    }];
    let read = read_devices(&write_devices(&devices));
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].key, "a1b2");
    assert_eq!(read[0].name, "Sound Booth Two");
}

#[test]
fn lines_that_are_not_mirrors_are_skipped() {
    let read = read_devices("garbage\n\na1b2\tStage Left");
    assert_eq!(
        read,
        vec![PairedMirror {
            key: "a1b2".into(),
            name: "Stage Left".into(),
        }]
    );
}
