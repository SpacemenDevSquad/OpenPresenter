use super::*;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

#[test]
fn ports_are_numbers_an_app_may_listen_on() {
    assert_eq!(parse_port(" 8543 "), Some(8543));
    assert_eq!(parse_port("65535"), Some(65535));
    assert_eq!(parse_port("80"), None);
    assert_eq!(parse_port("65536"), None);
    assert_eq!(parse_port("port"), None);
    assert_eq!(parse_port(""), None);
}

#[test]
fn people_are_told_the_address_to_open_on_their_remote() {
    let address = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20));
    assert_eq!(address_url(address, 9000), "http://192.168.1.20:9000");
    let address = IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1));
    assert_eq!(address_url(address, 9000), "http://[fe80::1]:9000");
}

#[test]
fn a_port_in_use_says_which_port() {
    assert!(port_problem(&NetworkError::PortTaken(8543)).contains("8543"));
}

#[test]
fn the_firewall_reminder_names_the_port_in_use() {
    assert!(firewall_note(9000).contains("9000"));
}
