//! Mermaid flowcharts with generated IDs and quoted labels.

use crate::graph::Graph;

/// Encode syntax characters using Mermaid decimal entities. No untrusted
/// device or port text is used as a diagram identifier or directive.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() {
            escaped.push(' ');
        } else if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '/' | ':') {
            escaped.push(c);
        } else {
            escaped.push_str(&format!("#{};", u32::from(c)));
        }
    }
    escaped
}

pub fn render(graph: &Graph) -> String {
    let mut out = String::from("flowchart LR\n");
    for node in graph.nodes() {
        out.push_str(&format!("    n{}[\"{}\"]\n", node.id, escape(&node.label)));
    }
    for edge in graph.edges() {
        let a = escape(edge.a.port.as_deref().unwrap_or("?"));
        let b = escape(edge.b.port.as_deref().unwrap_or("?"));
        out.push_str(&format!(
            "    n{} ---|\"{a} ↔ {b}\"| n{}\n",
            edge.a.node, edge.b.node
        ));
    }
    out
}
