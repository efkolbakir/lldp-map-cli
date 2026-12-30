//! Human-readable output from lldpd's lldpctl command.

use super::{
    Identifier, NeighborParser, NonZeroUsize, ParseReport, Protocol, Records, address, duplex,
    extend, field, identifier,
};

pub struct LldpctlParser;

enum State {
    Fields,
    Description(usize),
}

/// Remove the LLDP identifier subtype without splitting a value containing spaces.
fn typed_id(value: &str) -> Option<Identifier> {
    let (kind, rest) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
    match kind.to_ascii_lowercase().as_str() {
        "mac" | "ifname" | "ifalias" | "local" | "ip" | "iface" | "portcomponent"
        | "chassiscomponent" | "agentcircuitid" => identifier(rest.trim()),
        _ => identifier(value),
    }
}

impl NeighborParser for LldpctlParser {
    fn parse_at(&self, input: &str, first_line: NonZeroUsize) -> ParseReport {
        let mut records = Records::new(Protocol::Lldp);
        let mut state = State::Fields;
        for (number, raw) in super::lines(input, first_line) {
            let line = raw.trim();
            if records.boundary(line) || line.is_empty() {
                state = State::Fields;
                continue;
            }
            let indent = raw.len() - line.len();
            if matches!(state, State::Description(base) if indent > base) {
                extend(&mut records.record(number).system_description, line);
                continue;
            }
            state = State::Fields;
            let (key, value) = field(line);
            match key.as_str() {
                "interface" => {
                    records.flush();
                    let mut parts = value.split(',');
                    let n = records.record(number);
                    n.local_port = parts.next().and_then(|s| identifier(s.trim()));
                    if parts.any(|part| {
                        let (key, protocol) = field(part);
                        key == "via" && protocol.eq_ignore_ascii_case("cdp")
                    }) {
                        n.protocol = Protocol::Cdp;
                    }
                }
                "chassisid" => records.record(number).chassis_id = typed_id(value),
                "sysname" => records.record(number).device_id = identifier(value),
                "sysdescr" => {
                    extend(&mut records.record(number).system_description, value);
                    state = State::Description(indent);
                }
                "mgmtip" => address(records.record(number), value),
                "portid" => records.record(number).remote_port = typed_id(value),
                "portdescr" => extend(&mut records.record(number).port_description, value),
                "mau oper type" | "duplex" => records.record(number).duplex = duplex(value),
                _ => {}
            }
        }
        records.finish()
    }
}
