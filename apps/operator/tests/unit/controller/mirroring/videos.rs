use super::*;

/// A folder of its own under the system's temporary folder, removed at the
/// end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!(
            "openpresenter-mirror-videos-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        Self(folder)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_file_sent_in_parts_arrives_whole() {
    let scratch = Scratch::new("whole");
    let source = scratch.0.join("source.mp4");
    let copy = scratch.0.join("videos").join("copy.part");
    // A little over two parts, with every byte value.
    let length = (2 * PART + 1234) as usize;
    let original: Vec<u8> = (0..length).map(|at| (at % 251) as u8).collect();
    std::fs::create_dir_all(&scratch.0).expect("makes the folder");
    std::fs::write(&source, &original).expect("writes the source");
    let mut offset = 0;
    let mut parts = 0;
    loop {
        let (total, bytes) = read_part(&source, offset).expect("reads a part");
        assert_eq!(total, length as u64);
        assert!(bytes.len() as u64 <= PART);
        write_part(&copy, offset, &bytes).expect("writes a part");
        offset += bytes.len() as u64;
        parts += 1;
        if offset >= total {
            break;
        }
    }
    assert_eq!(parts, 3);
    assert_eq!(std::fs::read(&copy).expect("reads the copy"), original);
}

#[test]
fn starting_again_throws_away_what_came_before() {
    let scratch = Scratch::new("again");
    let copy = scratch.0.join("copy.part");
    write_part(&copy, 0, b"an older file, longer").expect("writes");
    write_part(&copy, 0, b"newer").expect("writes again");
    assert_eq!(std::fs::read(&copy).expect("reads"), b"newer");
}

#[test]
fn a_missing_file_can_not_be_read() {
    let scratch = Scratch::new("missing");
    assert!(read_part(&scratch.0.join("nothing.mp4"), 0).is_err());
}
