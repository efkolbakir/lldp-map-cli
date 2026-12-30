//! Cisco IOS "show cdp neighbors detail" reports.

use super::{
    NeighborParser, NonZeroUsize, ParseReport, Protocol, Records, address, duplex, extend, field,
    identifier,
};

pub struct CdpParser;

#[derive(Default)]
enum State {
    #[default]
    Fields,
    Version,
}

impl NeighborParser for CdpParser {
    fn parse_at(&self, input: &str, first_line: NonZeroUsize) -> ParseReport {
        let mut records = Records::new(Protocol::Cdp);
        let mut state = State::default();
        for (number, raw) in super::lines(input, first_line) {
            let line = raw.trim();
            if records.boundary(line) || line.is_empty() {
                state = State::Fields;
                continue;
            }
            let (key, value) = field(line);
            if key == "device id" {
                records.flush();
                records.record(number).device_id = identifier(value);
                state = State::Fields;
                continue;
            }
            if key == "interface"
                && records
                    .current
                    .as_ref()
                    .is_some_and(|n| n.local_port.is_some())
            {
                records.flush();
            }
            if records.current.is_none()
                && !matches!(
                    key.as_str(),
                    "interface" | "platform" | "entry address(es)" | "port id (outgoing port)"
                )
            {
                continue;
            }

            let n = records.record(number);
            match key.as_str() {
                "interface" => {
                    let (local, tail) = value.split_once(',').unwrap_or((value, ""));
                    n.local_port = identifier(local.trim());
                    let (key, port) = field(tail);
                    if key == "port id (outgoing port)" {
                        n.remote_port = identifier(port);
                    }
                }
                "port id (outgoing port)" => n.remote_port = identifier(value),
                "ip address" | "ipv6 address" => address(n, value),
                "platform" => {
                    n.platform = value
                        .split(',')
                        .next()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                }
                "duplex" => n.duplex = duplex(value),
                "version" => {
                    state = State::Version;
                    extend(&mut n.system_description, value);
                    continue;
                }
                "advertisement version"
                | "native vlan"
                | "vtp management domain"
                | "management address(es)"
                | "holdtime"
                | "entry address(es)" => {}
                _ if matches!(state, State::Version) => {
                    extend(&mut n.system_description, line);
                    continue;
                }
                _ => {}
            }
            state = State::Fields;
        }
        records.finish()
    }
}
