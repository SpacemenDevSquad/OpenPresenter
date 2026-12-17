use super::{Reader, boxes};

#[test]
fn boxes_are_split_by_their_sizes() {
    let mut bytes = vec![0, 0, 0, 10];
    bytes.extend_from_slice(b"abcd\x01\x02");
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes.extend_from_slice(b"rest\x03");
    let found = boxes(&bytes).unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(&found[0].kind, b"abcd");
    assert_eq!(found[0].body, &[1, 2]);
    // Size 0 runs to the end.
    assert_eq!(&found[1].kind, b"rest");
    assert_eq!(found[1].body, &[3]);
}

#[test]
fn large_sizes_are_read() {
    let mut bytes = vec![0, 0, 0, 1];
    bytes.extend_from_slice(b"big!");
    bytes.extend_from_slice(&17u64.to_be_bytes());
    bytes.push(9);
    let found = boxes(&bytes).unwrap();
    assert_eq!(found[0].body, &[9]);
}

#[test]
fn boxes_running_past_the_end_are_refused() {
    let mut bytes = vec![0, 0, 0, 40];
    bytes.extend_from_slice(b"abcd\x01");
    assert!(boxes(&bytes).is_err());
    // Smaller than its own header.
    let mut bytes = vec![0, 0, 0, 4];
    bytes.extend_from_slice(b"abcd");
    assert!(boxes(&bytes).is_err());
}

#[test]
fn numbers_are_read_big_endian_in_any_size() {
    let bytes = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    let mut reader = Reader::new(&bytes);
    assert_eq!(reader.sized(0).unwrap(), 0);
    assert_eq!(reader.sized(2).unwrap(), 0x0102);
    assert_eq!(reader.sized(4).unwrap(), 0x0304_0506);
    assert_eq!(reader.item_id(false).unwrap(), 0x0708);
    assert!(reader.u32().is_err());
}
