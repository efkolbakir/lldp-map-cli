use lldp_map_cli::{
    audit::{Allowlist, audit},
    model::{FindingCode, Neighbor, ParseReport, Protocol},
    parser::{ParseError, parse},
};
use std::num::NonZeroUsize;

fn codes(report: &ParseReport, list: Option<&Allowlist>) -> Vec<FindingCode> {
    audit(report, list).into_iter().map(|f| f.code).collect()
}

#[test]
fn half_duplex_is_independent_of_policy() -> Result<(), ParseError> {
    let report = parse(include_str!("../examples/cisco_cdp_detail.txt"))?;
    let list = Allowlist::parse("\u{feff} # campus\r\n access-01 \r\n\r\nLAB-sw-01\naccess-01");
    assert_eq!(codes(&report, None), [FindingCode::HalfDuplex]);
    assert_eq!(
        codes(&report, Some(&list)),
        [FindingCode::HalfDuplex, FindingCode::DeviceNotAllowed]
    );
    Ok(())
}

#[test]
fn empty_allowlist_denies_named_neighbors() -> Result<(), ParseError> {
    let report = parse(include_str!("../examples/linux_lldpctl.txt"))?;
    assert!(audit(&report, None).is_empty());
    assert_eq!(
        codes(&report, Some(&Allowlist::default())),
        [FindingCode::DeviceNotAllowed; 2]
    );
    Ok(())
}

#[test]
fn required_fields_are_checked_once_even_with_parser_diagnostics() -> Result<(), ParseError> {
    let report = parse("Device ID: \nInterface: , Port ID (outgoing port): ")?;
    let raw = ParseReport {
        neighbors: vec![Neighbor::new(Protocol::Cdp, NonZeroUsize::MIN)],
        ..Default::default()
    };
    assert_eq!(audit(&raw, None), report.findings);
    assert_eq!(
        codes(&report, Some(&Allowlist::default())),
        [
            FindingCode::MissingLocalPort,
            FindingCode::MissingDeviceId,
            FindingCode::MissingRemotePort
        ]
    );
    Ok(())
}
