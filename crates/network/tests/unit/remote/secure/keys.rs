use super::*;

#[test]
fn the_keys_and_code_depend_on_the_whole_exchange() {
    let transcript = transcript(&[1; 32], &[2; 32], &[3; 32]);
    let keys = derive(&[7; 32], &transcript);
    assert_ne!(keys.to_server, keys.to_client);
    assert_eq!(keys.code.len(), 6);
    assert!(keys.code.chars().all(|digit| digit.is_ascii_digit()));
    assert_eq!(derive(&[7; 32], &transcript), keys);
    assert_ne!(derive(&[8; 32], &transcript), keys);
    let other_identity = super::transcript(&[1; 32], &[2; 32], &[4; 32]);
    assert_ne!(derive(&[7; 32], &other_identity), keys);
}

/// The same as the web remote's `ts/secure/` gives: the two must agree to
/// the byte, or no remote could connect.
#[test]
fn the_keys_match_the_web_remotes() {
    let keys = derive(&[7; 32], &transcript(&[1; 32], &[2; 32], &[3; 32]));
    let hex = crate::remote::secure::to_hex;
    assert_eq!(
        hex(&keys.to_server),
        "aaeb5e8e8e5b1ec19b1f401f3ac75559256193776b4421824a31416b683c17d4"
    );
    assert_eq!(
        hex(&keys.to_client),
        "8a1044e05275e772669549e0e401f9ef222c4cd7b6ec3361d4aac61ebcf4d290"
    );
    assert_eq!(keys.code, "397289");
    let mut device = crate::remote::secure::Channel::new(&keys.to_server, &keys.to_client);
    assert_eq!(
        hex(&device.seal(br#"{"type":"next"}"#)),
        "ff88db2e6ba2722d881082104db9249579ed6be639530646512ff95848d5d8"
    );
}
