//! This computer's address on the local network, to show people where to
//! point a remote.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

/// The address other devices on the network can reach this computer at, or
/// `None` when it isn't on a network.
///
/// It asks the system which address it would send from: connecting a UDP
/// socket picks a route but sends nothing. The address is a documentation
/// one (TEST-NET-1) that is never contacted.
pub fn local_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let address = socket.local_addr().ok()?.ip();
    (!address.is_unspecified() && !address.is_loopback()).then_some(address)
}
