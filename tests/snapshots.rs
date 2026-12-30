use lldp_map_cli::{cli::OutputFormat, graph::Graph, parser::parse, render::render};

#[test]
fn combined_topology_matches_reviewed_snapshots() -> anyhow::Result<()> {
    let input = [
        include_str!("../examples/cisco_cdp_detail.txt"),
        include_str!("../examples/cisco_lldp_detail.txt"),
        include_str!("../examples/linux_lldpctl.txt"),
    ]
    .join("\n");
    let graph = Graph::from_neighbors(&parse(&input)?.neighbors);
    for (fmt, snapshot) in [
        (
            OutputFormat::Mermaid,
            include_str!("snapshots/topology.mmd"),
        ),
        (OutputFormat::Dot, include_str!("snapshots/topology.dot")),
        (OutputFormat::Json, include_str!("snapshots/topology.json")),
    ] {
        assert_eq!(
            render(&graph, fmt)?,
            snapshot.replace("\r\n", "\n"),
            "{fmt:?}"
        );
    }
    Ok(())
}
