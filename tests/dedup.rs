use lldp_map_cli::{
    graph::Graph,
    model::Protocol,
    parser::{ParseError, parse},
};

#[test]
fn reciprocal_cdp_and_lldp_reports_keep_parallel_links() -> Result<(), ParseError> {
    let report = parse(
        "a#show cdp neighbors detail\n\
        Device ID: b\nInterface: GigabitEthernet1, Port ID (outgoing port): Gi2\n\
        Device ID: b\nInterface: GigabitEthernet2, Port ID (outgoing port): Gi1\n\
        b#show lldp neighbors detail\nLocal Intf: Gi2\nSystem Name: a\nPort id: Gi1",
    )?;
    let graph = Graph::from_neighbors(&report.neighbors);
    assert_eq!(graph.nodes().len(), 2);
    assert_eq!(graph.edges().len(), 2);
    assert_eq!(
        graph.edges()[0]
            .protocols
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [Protocol::Cdp, Protocol::Lldp]
    );
    assert_eq!(graph.edges()[1].a.port.as_deref(), Some("Gi2"));
    Ok(())
}
