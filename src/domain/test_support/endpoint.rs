//! Endpoints for tests that talk to a loopback OBS.

use std::net::{IpAddr, Ipv4Addr};
use std::num::NonZeroU16;

use crate::domain::connection::endpoint::{ObsEndpoint, ObsHost};

/// `127.0.0.1` on `port`, the address every loopback OBS listens on.
pub(crate) fn loopback(port: u16) -> ObsEndpoint {
    let port = NonZeroU16::new(port).expect("a bound listener has a nonzero port");
    ObsEndpoint::new(ObsHost::Ip(IpAddr::V4(Ipv4Addr::LOCALHOST)), port)
}
