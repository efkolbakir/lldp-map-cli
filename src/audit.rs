//! Structural checks and Layer 2 policy checks for individual observations.

use std::collections::BTreeSet;

use crate::model::{AuditFinding, Duplex, FindingCode, Identifier, Neighbor, ParseReport};

/// Exact, case-sensitive device IDs. An explicitly empty list permits no IDs.
#[derive(Debug, Default)]
pub struct Allowlist(BTreeSet<Identifier>);

impl Allowlist {
    /// Read one ID per line, ignoring blank lines and full-line comments.
    pub fn parse(text: &str) -> Self {
        Self(
            text.trim_start_matches('\u{feff}')
                .lines()
                .map(str::trim)
                .filter(|s| !s.starts_with('#'))
                .filter_map(|s| s.parse().ok())
                .collect(),
        )
    }

    pub fn contains(&self, id: &Identifier) -> bool {
        self.0.contains(id)
    }
}

pub(crate) fn check_required(n: &Neighbor, findings: &mut BTreeSet<AuditFinding>) {
    for (missing, code, message) in [
        (
            n.local_port.is_none(),
            FindingCode::MissingLocalPort,
            "Local port is missing",
        ),
        (
            n.device_id.is_none(),
            FindingCode::MissingDeviceId,
            "Device ID is missing",
        ),
        (
            n.remote_port.is_none(),
            FindingCode::MissingRemotePort,
            "Remote port is missing",
        ),
    ] {
        if missing {
            findings.insert(AuditFinding {
                source_line: n.source_line,
                code,
                message: message.to_owned(),
            });
        }
    }
}

/// Audit before graph deduplication so a reciprocal full-duplex observation
/// cannot hide a half-duplex finding. Keep existing parser diagnostics once.
pub fn audit(report: &ParseReport, allowlist: Option<&Allowlist>) -> BTreeSet<AuditFinding> {
    let mut findings = report.findings.clone();
    for n in &report.neighbors {
        check_required(n, &mut findings);
        let source_line = n.source_line;
        if n.duplex == Some(Duplex::Half) {
            let port = n
                .local_port
                .as_ref()
                .map(Identifier::as_str)
                .unwrap_or("unknown port");
            findings.insert(AuditFinding {
                source_line,
                code: FindingCode::HalfDuplex,
                message: format!("Half-duplex reported on the link at {port:?}"),
            });
        }
        if let (Some(list), Some(id)) = (allowlist, &n.device_id)
            && !list.contains(id)
        {
            findings.insert(AuditFinding {
                source_line,
                code: FindingCode::DeviceNotAllowed,
                message: format!("Device {:?} is not on the allowlist", id.as_str()),
            });
        }
    }
    findings
}
