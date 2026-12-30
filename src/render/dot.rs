//! Undirected Graphviz DOT with a separate port label at each end.

use crate::graph::Graph;

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            c if c.is_control() => escaped.push(' '),
            _ => escaped.push(c),
        }
    }
    escaped
}

pub fn render(graph: &Graph) -> String {
    let mut out = String::from(
        "graph topology {\n  graph [rankdir=LR, nodesep=0.6, ranksep=1.6];\n  node [shape=box, style=rounded];\n  edge [fontsize=10, labeldistance=2.2];\n",
    );
    for node in graph.nodes() {
        out.push_str(&format!(
            "  n{} [label=\"{}\"];\n",
            node.id,
            escape(&node.label)
        ));
    }
    for edge in graph.edges() {
        let a = escape(edge.a.port.as_deref().unwrap_or("?"));
        let b = escape(edge.b.port.as_deref().unwrap_or("?"));
        out.push_str(&format!(
            "  n{} -- n{} [taillabel=\"{a}\", headlabel=\"{b}\"];\n",
            edge.a.node, edge.b.node
        ));
    }
    out.push_str("}\n");
    out
}
