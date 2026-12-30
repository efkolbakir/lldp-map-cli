use lldp_map_cli::model::{FindingCode, Identifier};
use lldp_map_cli::parser::{self, InputFormat, ParseError};

#[test]
fn detects_all_three_examples_without_prompts() -> Result<(), ParseError> {
    for (text, format, peer) in [
        (
            include_str!("../examples/cisco_cdp_detail.txt"),
            InputFormat::Cdp,
            "access-01",
        ),
        (
            include_str!("../examples/cisco_lldp_detail.txt"),
            InputFormat::IosLldp,
            "core-01",
        ),
        (
            include_str!("../examples/linux_lldpctl.txt"),
            InputFormat::Lldpctl,
            "access-01",
        ),
    ] {
        let bare = text.lines().skip(1).collect::<Vec<_>>().join("\r\n");
        assert_eq!(parser::detect_format(&bare)?, format);
        let report = parser::parse(&bare)?;
        assert_eq!(report.neighbors.len(), 2);
        assert!(report.findings.is_empty());
        assert_eq!(
            report.neighbors[0]
                .device_id
                .as_ref()
                .map(Identifier::as_str),
            Some(peer)
        );
    }
    Ok(())
}

#[test]
fn truncated_block_has_absolute_line_numbers() -> Result<(), ParseError> {
    let report = parser::parse(
        "a#show cdp neighbors detail\nDevice ID: b\nInterface: Gi1, Port ID (outgoing port): Gi2\nb#show lldp neighbors detail\nLocal Intf: Gi2\nSystem Name: a",
    )?;
    assert_eq!(
        report
            .findings
            .iter()
            .map(|f| (f.source_line.get(), f.code))
            .collect::<Vec<_>>(),
        [(5, FindingCode::MissingRemotePort)]
    );
    Ok(())
}
