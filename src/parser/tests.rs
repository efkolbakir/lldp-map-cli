use super::*;
use crate::model::FindingCode;

const CDP: &str = include_str!("../../examples/cisco_cdp_detail.txt");
const IOS: &str = include_str!("../../examples/cisco_lldp_detail.txt");
const LINUX: &str = include_str!("../../examples/linux_lldpctl.txt");

fn id(value: &Option<Identifier>) -> Option<&str> {
    value.as_ref().map(Identifier::as_str)
}

#[test]
fn detects_bare_reports_and_rejects_unrecognized_text() {
    for (input, format) in [
        (CDP, InputFormat::Cdp),
        (IOS, InputFormat::IosLldp),
        (LINUX, InputFormat::Lldpctl),
    ] {
        let bare = input.lines().skip(1).collect::<Vec<_>>().join("\r\n");
        assert_eq!(detect_format(&bare), Ok(format));
    }
    assert_eq!(detect_format(" \n\t"), Err(ParseError::Empty));
    assert_eq!(
        parse("Interface: down\nnot an LLDP report"),
        Err(ParseError::UnknownFormat)
    );
}

#[test]
fn cdp_tracks_version_and_both_endpoints() -> Result<(), ParseError> {
    let report = parse(CDP)?;
    assert!(report.findings.is_empty());
    assert_eq!(report.neighbors.len(), 2);
    let first = &report.neighbors[0];
    assert_eq!(first.protocol, Protocol::Cdp);
    assert_eq!(first.source_line.get(), 3);
    assert_eq!(id(&first.local_device), Some("core-01"));
    assert_eq!(id(&first.local_port), Some("GigabitEthernet1/0/1"));
    assert_eq!(id(&first.device_id), Some("access-01"));
    assert_eq!(id(&first.remote_port), Some("GigabitEthernet1/0/48"));
    assert_eq!(first.platform.as_deref(), Some("cisco C9200L-48T-4G"));
    assert_eq!(first.management_addresses.len(), 1);
    assert!(
        first
            .system_description
            .as_deref()
            .is_some_and(|s| s.contains("\nVersion") && !s.contains("advertisement"))
    );
    assert_eq!(first.duplex, Some(Duplex::Full));
    assert_eq!(report.neighbors[1].duplex, Some(Duplex::Half));
    Ok(())
}

#[test]
fn ios_does_not_infer_duplex_from_media_capabilities() -> Result<(), ParseError> {
    let report = parse(IOS)?;
    assert_eq!(report.neighbors.len(), 2);
    assert!(report.findings.is_empty());
    let first = &report.neighbors[0];
    assert_eq!(first.protocol, Protocol::Lldp);
    assert_eq!(id(&first.local_device), Some("access-01"));
    assert_eq!(id(&first.local_port), Some("Gi1/0/48"));
    assert_eq!(id(&first.chassis_id), Some("0200.0000.0001"));
    assert_eq!(id(&first.remote_port), Some("Gi1/0/1"));
    assert_eq!(first.duplex, None);
    assert_eq!(first.management_addresses.len(), 2);
    assert_eq!(
        first
            .system_description
            .as_deref()
            .map(|s| s.lines().count()),
        Some(2)
    );
    assert_eq!(id(&report.neighbors[1].device_id), Some("app-01"));
    Ok(())
}

#[test]
fn lldpctl_retains_multiline_text_and_strips_id_types() -> Result<(), ParseError> {
    let report = parse(LINUX)?;
    assert!(report.findings.is_empty());
    assert_eq!(report.neighbors.len(), 2);
    let first = &report.neighbors[0];
    assert_eq!(id(&first.local_device), Some("app-01"));
    assert_eq!(id(&first.chassis_id), Some("02:00:00:00:00:11"));
    assert_eq!(id(&first.local_port), Some("enp1s0"));
    assert_eq!(id(&first.remote_port), Some("Gi1/0/12"));
    assert_eq!(first.management_addresses.len(), 2);
    assert_eq!(first.duplex, Some(Duplex::Full));
    assert_eq!(
        first
            .system_description
            .as_deref()
            .map(|s| s.lines().count()),
        Some(2)
    );
    assert_eq!(report.neighbors[1].management_addresses.len(), 1);
    Ok(())
}

#[test]
fn incomplete_records_emit_findings_even_at_eof() -> Result<(), ParseError> {
    for input in [
        "Device ID: \r\nInterface: , Port ID (outgoing port):",
        "Chassis id: 0200.0000.0001\nSystem Name: - not advertised\nPort id:",
        "LLDP neighbors:\n  ChassisID: mac 02:00:00:00:00:11\n  PortID: ifname",
    ] {
        let report = parse(input)?;
        assert_eq!(report.neighbors.len(), 1);
        assert_eq!(
            report.findings.iter().map(|f| f.code).collect::<Vec<_>>(),
            [
                FindingCode::MissingLocalPort,
                FindingCode::MissingDeviceId,
                FindingCode::MissingRemotePort
            ]
        );
    }
    Ok(())
}

#[test]
fn new_records_do_not_inherit_missing_values() -> Result<(), ParseError> {
    let report = parse(
        "\u{feff}Device ID: sw1\r\nInterface: Gi1, Port ID (outgoing port): Gi2\r\nDuplex: half\r\nDevice ID: sw2\r\nInterface: Gi3",
    )?;
    assert_eq!(report.neighbors.len(), 2);
    assert_eq!(report.neighbors[1].duplex, None);
    assert_eq!(report.neighbors[1].remote_port, None);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(
        report.findings.first().map(|f| f.source_line.get()),
        Some(4)
    );
    Ok(())
}

#[test]
fn concatenated_commands_preserve_hosts_and_line_numbers() -> Result<(), ParseError> {
    let input = format!("{CDP}\n{IOS}\n{LINUX}\nsw#show lldp neighbors detail\nLocal Intf: Gi2");
    let report = parse(&input)?;
    assert_eq!(report.neighbors.len(), 7);
    assert_eq!(report.findings.len(), 2);
    assert_eq!(id(&report.neighbors[6].local_device), Some("sw"));
    assert!(
        report
            .findings
            .iter()
            .all(|f| f.source_line.get() == input.lines().count())
    );
    Ok(())
}

#[test]
fn a_wrapped_cdp_port_and_an_ipv6_address_survive_colon_splitting() -> Result<(), ParseError> {
    let report = parse(
        "Device ID: edge\nInterface: Gi1,\n Port ID (outgoing port): eth0\nIPv6 address: 2001:db8::1 (global)",
    )?;
    assert!(report.findings.is_empty());
    assert_eq!(report.neighbors[0].management_addresses.len(), 1);
    assert_eq!(id(&report.neighbors[0].remote_port), Some("eth0"));
    Ok(())
}
