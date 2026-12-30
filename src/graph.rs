//! Deterministic undirected topology built from directed neighbor observations.

use std::{
    collections::{BTreeMap, BTreeSet},
    net::IpAddr,
};

use serde::Serialize;

use crate::model::{Identifier, Neighbor, Protocol};

/// Keep unnamed local hosts and chassis IDs distinct from literal device names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Named,
    Chassis,
    Local,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Node {
    pub id: usize,
    pub label: String,
    pub kind: NodeKind,
    pub management_addresses: BTreeSet<IpAddr>,
}

/// The node index and its own port always move together when ordering a link.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Endpoint {
    pub node: usize,
    pub port: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Edge {
    pub a: Endpoint,
    pub b: Endpoint,
    pub protocols: BTreeSet<Protocol>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Graph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

type Device<'a> = (&'a str, NodeKind);

fn devices(n: &Neighbor) -> (Device<'_>, Option<Device<'_>>) {
    fn named(id: &Identifier) -> Device<'_> {
        (id.as_str(), NodeKind::Named)
    }
    let local = n
        .local_device
        .as_ref()
        .map(named)
        .unwrap_or(("Local device", NodeKind::Local));
    let remote = n.device_id.as_ref().map(named).or_else(|| {
        n.chassis_id
            .as_ref()
            .map(|id| (id.as_str(), NodeKind::Chassis))
    });
    (local, remote)
}

/// Only shorten recognized Cisco prefixes followed by a numeric interface ID.
/// Linux names and arbitrary port descriptions retain their original spelling.
fn port_name(port: &Identifier) -> String {
    let raw = port.as_str();
    let Some(index) = raw.find(|c: char| c.is_ascii_digit()) else {
        return raw.to_owned();
    };
    let (prefix, number) = raw.split_at(index);
    let short = match prefix.trim_end().to_ascii_lowercase().as_str() {
        "fastethernet" | "fa" => "Fa",
        "gigabitethernet" | "gi" => "Gi",
        "tengigabitethernet" | "tengige" | "te" => "Te",
        "twentyfivegige" | "twe" => "Twe",
        "fortygigabitethernet" | "fortygige" | "fo" => "Fo",
        "hundredgige" | "hu" => "Hu",
        "port-channel" | "po" => "Po",
        _ => return raw.to_owned(),
    };
    format!("{short}{number}")
}

impl Graph {
    /// Build a graph from one capture. Reports without a local hostname share
    /// one anonymous local node. A remote without either identifier has no edge
    /// and remains available in the original parse report for auditing.
    pub fn from_neighbors(neighbors: &[Neighbor]) -> Self {
        let mut addresses = BTreeMap::<Device<'_>, BTreeSet<IpAddr>>::new();
        for n in neighbors {
            let (local, remote) = devices(n);
            addresses.entry(local).or_default();
            if let Some(remote) = remote {
                addresses
                    .entry(remote)
                    .or_default()
                    .extend(&n.management_addresses);
            }
        }

        // Assign IDs only after discovering all nodes, independent of input order.
        let mut ids = BTreeMap::new();
        let mut nodes = Vec::with_capacity(addresses.len());
        for (device, management_addresses) in addresses {
            let id = nodes.len();
            ids.insert(device, id);
            nodes.push(Node {
                id,
                label: device.0.to_owned(),
                kind: device.1,
                management_addresses,
            });
        }

        let mut links = BTreeMap::<(Endpoint, Endpoint), BTreeSet<Protocol>>::new();
        for n in neighbors {
            let (local, Some(remote)) = devices(n) else {
                continue;
            };
            // Both keys were inserted by the first pass over this same slice.
            let a = Endpoint {
                node: ids[&local],
                port: n.local_port.as_ref().map(port_name),
            };
            let b = Endpoint {
                node: ids[&remote],
                port: n.remote_port.as_ref().map(port_name),
            };
            let key = if a <= b { (a, b) } else { (b, a) };
            links.entry(key).or_default().insert(n.protocol);
        }
        let edges = links
            .into_iter()
            .map(|((a, b), protocols)| Edge { a, b, protocols })
            .collect();
        Self { nodes, edges }
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{ParseError, parse};

    #[test]
    fn reciprocal_reports_merge_and_retain_both_protocols() -> Result<(), ParseError> {
        let input = format!(
            "{}\n{}\n{}",
            include_str!("../examples/cisco_cdp_detail.txt"),
            include_str!("../examples/cisco_lldp_detail.txt"),
            include_str!("../examples/linux_lldpctl.txt")
        );
        let report = parse(&input)?;
        assert_eq!(report.neighbors.len(), 6);
        let graph = Graph::from_neighbors(&report.neighbors);
        assert_eq!(graph.nodes().len(), 5);
        assert_eq!(graph.edges().len(), 4);
        let edge = &graph.edges()[1];
        assert_eq!(graph.nodes()[edge.a.node].label, "access-01");
        assert_eq!(graph.nodes()[edge.b.node].label, "core-01");
        assert_eq!(edge.a.port.as_deref(), Some("Gi1/0/48"));
        assert_eq!(edge.b.port.as_deref(), Some("Gi1/0/1"));
        assert_eq!(
            edge.protocols,
            BTreeSet::from([Protocol::Cdp, Protocol::Lldp])
        );
        assert_eq!(graph.nodes()[edge.a.node].management_addresses.len(), 2);
        Ok(())
    }

    #[test]
    fn duplicate_observations_collapse_but_parallel_links_survive() -> Result<(), ParseError> {
        let report = parse(
            "a#show lldp neighbors detail\n\
            Local Intf: Gi1\nSystem Name: b\nPort id: Gi2\n\
            Local Intf: Gi1\nSystem Name: b\nPort id: Gi2\n\
            Local Intf: Gi2\nSystem Name: b\nPort id: Gi1",
        )?;
        let graph = Graph::from_neighbors(&report.neighbors);
        assert_eq!(graph.nodes().len(), 2);
        assert_eq!(graph.edges().len(), 2);
        assert_eq!(graph.edges()[0].a.port.as_deref(), Some("Gi1"));
        assert_eq!(graph.edges()[1].a.port.as_deref(), Some("Gi2"));
        Ok(())
    }

    #[test]
    fn missing_names_use_distinct_chassis_and_local_identities() -> Result<(), ParseError> {
        let report = parse(
            "Local Intf: eth0\nChassis id: abc\nPort id: e1\n\
            Local Intf: eth1\nSystem Name: abc\nLocal Intf: eth2\nPort id: e3",
        )?;
        let graph = Graph::from_neighbors(&report.neighbors);
        assert_eq!(graph.nodes().len(), 3);
        assert_eq!(graph.edges().len(), 2);
        assert_eq!(
            graph
                .nodes()
                .iter()
                .map(|n| n.kind)
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([NodeKind::Local, NodeKind::Named, NodeKind::Chassis])
        );
        assert!(
            graph
                .edges()
                .iter()
                .any(|e| e.a.port.is_none() || e.b.port.is_none())
        );
        assert_eq!(report.findings.len(), 3);
        Ok(())
    }

    #[test]
    fn only_known_interface_prefixes_are_shortened() -> Result<(), crate::model::BlankIdentifier> {
        for (port, expected) in [
            ("GigabitEthernet1/2", "Gi1/2"),
            ("TenGigabitEthernet 0/1", "Te0/1"),
            ("enp3s0", "enp3s0"),
            ("Port A 1", "Port A 1"),
            ("Uplink α", "Uplink α"),
        ] {
            assert_eq!(port_name(&port.parse()?), expected);
        }
        Ok(())
    }
}
