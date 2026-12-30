//! Cisco IOS "show lldp neighbors detail" reports.

use super::{
    NeighborParser, NonZeroUsize, ParseReport, Protocol, Records, address, duplex, extend, field,
    identifier,
};

pub struct IosLldpParser;

enum State {
    Fields,
    Description,
    Management,
}

impl NeighborParser for IosLldpParser {
    fn parse_at(&self, input: &str, first_line: NonZeroUsize) -> ParseReport {
        let mut records = Records::new(Protocol::Lldp);
        let mut state = State::Fields;
        for (number, raw) in super::lines(input, first_line) {
            let line = raw.trim();
            if records.boundary(line) || line.is_empty() {
                state = State::Fields;
                continue;
            }
            let (key, value) = field(line);
            match key.as_str() {
                "local intf" | "local interface" => {
                    records.flush();
                    records.record(number).local_port = identifier(value);
                }
                "chassis id" => {
                    if records
                        .current
                        .as_ref()
                        .is_some_and(|n| n.chassis_id.is_some())
                    {
                        records.flush();
                    }
                    records.record(number).chassis_id = identifier(value);
                }
                "system name" => records.record(number).device_id = identifier(value),
                "port id" => records.record(number).remote_port = identifier(value),
                "port description" => extend(&mut records.record(number).port_description, value),
                "system description" => {
                    state = State::Description;
                    extend(&mut records.record(number).system_description, value);
                    continue;
                }
                "management addresses" | "management address" => {
                    state = State::Management;
                    address(records.record(number), value);
                    continue;
                }
                "ip" | "ipv4" | "ipv6" | "ip address" if matches!(state, State::Management) => {
                    address(records.record(number), value);
                    continue;
                }
                // Advertised HD/FD capabilities do not indicate the active mode.
                "duplex" | "mau oper type" | "media attachment unit type" => {
                    records.record(number).duplex = duplex(value);
                }
                "time remaining"
                | "system capabilities"
                | "enabled capabilities"
                | "physical media capabilities"
                | "vlan id" => {}
                _ if matches!(state, State::Description) => {
                    extend(&mut records.record(number).system_description, line);
                    continue;
                }
                _ => {}
            }
            state = State::Fields;
        }
        records.finish()
    }
}
