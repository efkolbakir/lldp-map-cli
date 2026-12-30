//! Detect and parse detail reports, preserving the original line numbers.

mod cdp;
mod lldp_ios;
mod lldpctl;

#[cfg(test)]
mod tests;

use std::num::NonZeroUsize;

pub use cdp::CdpParser;
pub use lldp_ios::IosLldpParser;
pub use lldpctl::LldpctlParser;
use thiserror::Error;

use crate::model::{Duplex, Identifier, Neighbor, ParseReport, Protocol};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputFormat {
    Cdp,
    IosLldp,
    Lldpctl,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("the input is empty")]
    Empty,
    #[error("expected Cisco CDP detail, Cisco LLDP detail or lldpctl output")]
    UnknownFormat,
}

/// Parse a single known format. Partial records are returned with findings.
pub trait NeighborParser {
    fn parse(&self, input: &str) -> ParseReport {
        self.parse_at(input, NonZeroUsize::MIN)
    }

    /// Keep diagnostic locations relative to the full capture.
    fn parse_at(&self, input: &str, first_line: NonZeroUsize) -> ParseReport;
}

impl InputFormat {
    fn parser(self) -> &'static dyn NeighborParser {
        match self {
            Self::Cdp => &CdpParser,
            Self::IosLldp => &IosLldpParser,
            Self::Lldpctl => &LldpctlParser,
        }
    }
}

/// Identify a report from its command or distinctive field labels.
pub fn detect_format(input: &str) -> Result<InputFormat, ParseError> {
    let input = input.trim_start_matches('\u{feff}').trim();
    if input.is_empty() {
        return Err(ParseError::Empty);
    }
    for line in input.lines().map(str::trim) {
        if let Some((format, _)) = command(line) {
            return Ok(format);
        }
        let (key, value) = field(line);
        match key.as_str() {
            "device id" | "entry address(es)" | "port id (outgoing port)" => {
                return Ok(InputFormat::Cdp);
            }
            "interface"
                if value
                    .to_ascii_lowercase()
                    .contains("port id (outgoing port)") =>
            {
                return Ok(InputFormat::Cdp);
            }
            "lldp neighbors" | "sysname" | "chassisid" | "portid" => {
                return Ok(InputFormat::Lldpctl);
            }
            "interface" if value.to_ascii_lowercase().contains("via:") => {
                return Ok(InputFormat::Lldpctl);
            }
            "local intf" | "local interface" | "chassis id" | "system name" | "port id" => {
                return Ok(InputFormat::IosLldp);
            }
            _ => {}
        }
    }
    Err(ParseError::UnknownFormat)
}

/// Accept a bare report or multiple command-delimited reports in the same capture.
pub fn parse(input: &str) -> Result<ParseReport, ParseError> {
    let input = input.trim_start_matches('\u{feff}');
    let mut format = detect_format(input)?;
    let mut report = ParseReport::default();
    let mut start = 0;
    let mut offset = 0;
    let mut first = NonZeroUsize::MIN;
    for (index, line) in input.split_inclusive('\n').enumerate() {
        if let Some((next, _)) = command(line.trim()) {
            if offset > start {
                append(
                    &mut report,
                    format.parser().parse_at(&input[start..offset], first),
                );
            }
            start = offset;
            first = NonZeroUsize::MIN.saturating_add(index);
            format = next;
        }
        offset += line.len();
    }
    append(
        &mut report,
        format.parser().parse_at(&input[start..], first),
    );
    Ok(report)
}

fn append(report: &mut ParseReport, mut block: ParseReport) {
    report.neighbors.append(&mut block.neighbors);
    report.findings.append(&mut block.findings);
}

fn command(line: &str) -> Option<(InputFormat, Option<Identifier>)> {
    let (prompt, cmd) = line.rsplit_once(['#', '>', '$']).unwrap_or(("", line));
    let cmd = cmd.trim();
    if cmd.eq_ignore_ascii_case("lldpctl") || cmd.eq_ignore_ascii_case("sudo lldpctl") {
        let host = prompt
            .rsplit_once('@')
            .and_then(|(_, tail)| tail.split([':', ' ', ']']).next()?.parse().ok());
        return Some((InputFormat::Lldpctl, host));
    }
    let format = if cmd.eq_ignore_ascii_case("show cdp neighbors detail") {
        InputFormat::Cdp
    } else if cmd.eq_ignore_ascii_case("show lldp neighbors detail") {
        InputFormat::IosLldp
    } else {
        return None;
    };
    Some((format, prompt.parse().ok()))
}

fn lines(input: &str, first: NonZeroUsize) -> impl Iterator<Item = (NonZeroUsize, &str)> {
    input
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
        .map(move |(i, line)| (first.saturating_add(i), line.trim_end()))
}

fn field(line: &str) -> (String, &str) {
    match line.split_once(':') {
        Some((key, value)) => (key.trim().to_ascii_lowercase(), value.trim()),
        None => (String::new(), ""),
    }
}

fn identifier(value: &str) -> Option<Identifier> {
    if ["not advertised", "- not advertised", "not available", "n/a"]
        .iter()
        .any(|marker| value.eq_ignore_ascii_case(marker))
    {
        return None;
    }
    value.parse().ok()
}

fn address(neighbor: &mut Neighbor, value: &str) {
    if let Some(ip) = value.split_whitespace().next().and_then(|s| s.parse().ok()) {
        neighbor.management_addresses.insert(ip);
    }
}

fn duplex(value: &str) -> Option<Duplex> {
    let mut words = value.split(|c: char| !c.is_ascii_alphabetic());
    words.find_map(|word| {
        if word.eq_ignore_ascii_case("half") {
            Some(Duplex::Half)
        } else if word.eq_ignore_ascii_case("full") {
            Some(Duplex::Full)
        } else {
            None
        }
    })
}

fn extend(text: &mut Option<String>, line: &str) {
    if line.is_empty() {
        return;
    }
    let text = text.get_or_insert_with(String::new);
    if !text.is_empty() {
        text.push('\n');
    }
    text.push_str(line);
}

/// Each parser owns the format-specific state. Record boundaries and required
/// fields are handled here so all formats produce the same diagnostics.
struct Records {
    report: ParseReport,
    current: Option<Neighbor>,
    host: Option<Identifier>,
    protocol: Protocol,
}

impl Records {
    fn new(protocol: Protocol) -> Self {
        Self {
            report: ParseReport::default(),
            current: None,
            host: None,
            protocol,
        }
    }

    fn boundary(&mut self, line: &str) -> bool {
        if let Some((_, host)) = command(line) {
            self.flush();
            self.host = host;
        } else if (line.starts_with("----") && line.bytes().all(|b| b == b'-'))
            || line.ends_with(['#', '>', '$']) && !line.contains(char::is_whitespace)
            || line.starts_with("Total entries displayed")
            || line.starts_with("Total cdp entries displayed")
        {
            self.flush();
        } else {
            return false;
        }
        true
    }

    fn record(&mut self, line: NonZeroUsize) -> &mut Neighbor {
        self.current.get_or_insert_with(|| {
            let mut neighbor = Neighbor::new(self.protocol, line);
            neighbor.local_device = self.host.clone();
            neighbor
        })
    }

    fn flush(&mut self) {
        let Some(n) = self.current.take() else { return };
        crate::audit::check_required(&n, &mut self.report.findings);
        self.report.neighbors.push(n);
    }

    fn finish(mut self) -> ParseReport {
        self.flush();
        self.report
    }
}
