//! Text renderers share the graph's canonical node and edge order.

pub mod dot;
pub mod mermaid;

use crate::{cli::OutputFormat, graph::Graph};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("failed to serialize the topology as JSON: {0}")]
    Json(#[from] serde_json::Error),
}

/// Return UTF-8 text with a single trailing LF on every platform.
pub fn render(graph: &Graph, format: OutputFormat) -> Result<String, RenderError> {
    match format {
        OutputFormat::Mermaid => Ok(mermaid::render(graph)),
        OutputFormat::Dot => Ok(dot::render(graph)),
        OutputFormat::Json => {
            let mut json = serde_json::to_string_pretty(graph)?;
            json.push('\n');
            Ok(json)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    const FORMATS: [OutputFormat; 3] =
        [OutputFormat::Mermaid, OutputFormat::Dot, OutputFormat::Json];

    #[test]
    fn every_permutation_of_example_reports_renders_identically() -> anyhow::Result<()> {
        let mut records = parse(&format!(
            "{}\n{}\n{}",
            include_str!("../../examples/cisco_cdp_detail.txt"),
            include_str!("../../examples/cisco_lldp_detail.txt"),
            include_str!("../../examples/linux_lldpctl.txt")
        ))?
        .neighbors;
        let reference = Graph::from_neighbors(&records);
        let mut count = 0;
        // Use mixed-radix digits to enumerate the permutations by index.
        for mut index in 0..(1..=records.len()).product::<usize>() {
            let mut permutation = records.clone();
            for size in (2..=permutation.len()).rev() {
                permutation.swap(index % size, size - 1);
                index /= size;
            }
            let graph = Graph::from_neighbors(&permutation);
            for fmt in FORMATS {
                assert_eq!(render(&graph, fmt)?, render(&reference, fmt)?);
            }
            count += 1;
        }
        assert_eq!(count, 720);
        records.extend_from_within(..);
        assert_eq!(Graph::from_neighbors(&records), reference);
        Ok(())
    }

    #[test]
    fn punctuation_and_unicode_are_label_data_only() -> anyhow::Result<()> {
        let report = parse(
            "sw#show lldp neighbors detail\nLocal Intf: e|1\nSystem Name: büro \"x\" [a] <b> %%\nPort id: p\\2",
        )?;
        let graph = Graph::from_neighbors(&report.neighbors);
        let mermaid = render(&graph, OutputFormat::Mermaid)?;
        assert!(mermaid.contains("büro #34;x#34; #91;a#93; #60;b#62; #37;#37;"));
        assert!(mermaid.contains("e#124;1"));
        assert_eq!(mermaid.lines().count(), 4);
        let dot = render(&graph, OutputFormat::Dot)?;
        assert!(dot.contains("büro \\\"x\\\" [a] <b> %%"));
        assert!(dot.contains("p\\\\2"));
        let json: serde_json::Value = serde_json::from_str(&render(&graph, OutputFormat::Json)?)?;
        assert_eq!(json["nodes"][0]["label"], "büro \"x\" [a] <b> %%");
        Ok(())
    }

    #[test]
    fn empty_graphs_are_well_formed_and_lf_terminated() -> anyhow::Result<()> {
        let graph = Graph::default();
        for fmt in FORMATS {
            let output = render(&graph, fmt)?;
            assert!(output.ends_with('\n'));
            assert!(!output.ends_with("\n\n"));
            assert!(!output.contains('\r'));
        }
        assert_eq!(render(&graph, OutputFormat::Mermaid)?, "flowchart LR\n");
        assert!(render(&graph, OutputFormat::Dot)?.ends_with("}\n"));
        assert_eq!(
            serde_json::to_value(graph)?,
            serde_json::json!({"nodes":[],"edges":[]})
        );
        Ok(())
    }
}
