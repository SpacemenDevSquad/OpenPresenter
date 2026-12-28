use super::*;

#[test]
fn the_master_reads_back_as_written() {
    let master = Master {
        host: "192.168.1.20".into(),
        port: 8543,
        identity: Some("ab12".into()),
        secret: Some("cd34".into()),
    };
    assert_eq!(read_master(&write_master(&master)), Some(master));
}

#[test]
fn a_master_not_paired_yet_has_no_key_or_secret() {
    let master = Master {
        host: "church-mac.local".into(),
        port: 9000,
        identity: None,
        secret: None,
    };
    assert_eq!(read_master(&write_master(&master)), Some(master));
}

#[test]
fn nothing_remembered_is_no_master() {
    assert_eq!(read_master(""), None);
    assert_eq!(read_master("host\tnot a port"), None);
}

#[test]
fn an_address_is_written_with_its_port() {
    assert_eq!(master_address("192.168.1.250", 8543), "192.168.1.250:8543");
    assert_eq!(master_address("fe80::1", 8543), "[fe80::1]:8543");
}
