//! Domain types shared by report parsers, topology construction and auditing.

use std::{collections::BTreeSet, fmt, net::IpAddr, num::NonZeroUsize, str::FromStr};

use serde::Serialize;
use thiserror::Error;

/// A device or port identifier, trimmed without changing its case or internal spacing.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Identifier(String);

/// A blank identifier cannot represent a topology endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("device or port identifier is blank")]
pub struct BlankIdentifier;

impl FromStr for Identifier {
    type Err = BlankIdentifier;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let value = raw.trim();
        if value.is_empty() {
            return Err(BlankIdentifier);
        }
        Ok(Self(value.to_owned()))
    }
}

impl Identifier {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Cdp,
    Lldp,
}

/// An explicitly reported duplex mode. An unreported mode is represented by None.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Duplex {
    Full,
    Half,
}

/// One directed observation before reciprocal links are merged.
/// Absent fields stay absent so that incomplete records can still be audited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Neighbor {
    pub protocol: Protocol,
    /// The reporting host, if the capture includes its name.
    pub local_device: Option<Identifier>,
    pub local_port: Option<Identifier>,
    /// CDP Device ID or LLDP System Name, independent of the chassis ID.
    pub device_id: Option<Identifier>,
    pub chassis_id: Option<Identifier>,
    pub remote_port: Option<Identifier>,
    pub port_description: Option<String>,
    pub system_description: Option<String>,
    pub platform: Option<String>,
    pub management_addresses: BTreeSet<IpAddr>,
    pub duplex: Option<Duplex>,
    /// One-based line number of the first line of this record.
    pub source_line: NonZeroUsize,
}

impl Neighbor {
    /// Begin an observation before its optional fields have been read.
    pub fn new(protocol: Protocol, source_line: NonZeroUsize) -> Self {
        Self {
            protocol,
            local_device: None,
            local_port: None,
            device_id: None,
            chassis_id: None,
            remote_port: None,
            port_description: None,
            system_description: None,
            platform: None,
            management_addresses: BTreeSet::new(),
            duplex: None,
            source_line,
        }
    }
}

/// Stable machine-readable codes for input and configuration findings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCode {
    MissingLocalPort,
    MissingDeviceId,
    MissingRemotePort,
    HalfDuplex,
    DeviceNotAllowed,
}

/// Findings sort by input location, then by code and message.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct AuditFinding {
    pub source_line: NonZeroUsize,
    pub code: FindingCode,
    pub message: String,
}

/// Preserve observations in input order and collect each distinct finding once.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct ParseReport {
    pub neighbors: Vec<Neighbor>,
    pub findings: BTreeSet<AuditFinding>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_preserve_case_and_internal_spaces() -> Result<(), BlankIdentifier> {
        let id = "  Port  A/1\r\n".parse::<Identifier>()?;
        assert_eq!(id.as_str(), "Port  A/1");
        assert_eq!(id.to_string(), "Port  A/1");
        assert_eq!(" \t ".parse::<Identifier>(), Err(BlankIdentifier));
        Ok(())
    }

    #[test]
    fn incomplete_observations_keep_unknown_fields() {
        let neighbor = Neighbor::new(Protocol::Lldp, NonZeroUsize::MIN);
        assert!(neighbor.device_id.is_none());
        assert!(neighbor.remote_port.is_none());
        assert!(neighbor.duplex.is_none());
        assert!(neighbor.management_addresses.is_empty());
    }

    #[test]
    fn addresses_are_unique_and_sorted_in_json() -> Result<(), serde_json::Error> {
        let mut neighbor = Neighbor::new(Protocol::Cdp, NonZeroUsize::MIN);
        for last in [20, 2, 20] {
            neighbor
                .management_addresses
                .insert(IpAddr::from([192, 0, 2, last]));
        }
        let json = serde_json::to_value(neighbor)?;
        assert_eq!(
            json["management_addresses"],
            serde_json::json!(["192.0.2.2", "192.0.2.20"])
        );
        assert_eq!(json["protocol"], "cdp");
        Ok(())
    }

    #[test]
    fn repeated_findings_are_deduplicated_and_ordered() -> Result<(), serde_json::Error> {
        let mut report = ParseReport::default();
        for line in [9, 3, 9] {
            if let Some(source_line) = NonZeroUsize::new(line) {
                report.findings.insert(AuditFinding {
                    source_line,
                    code: FindingCode::MissingRemotePort,
                    message: "Remote port is missing".into(),
                });
            }
        }
        let json = serde_json::to_value(report)?;
        assert_eq!(json["findings"].as_array().map(Vec::len), Some(2));
        assert_eq!(json["findings"][0]["source_line"], 3);
        assert_eq!(json["findings"][1]["source_line"], 9);
        assert_eq!(json["findings"][0]["code"], "missing_remote_port");
        Ok(())
    }
}
