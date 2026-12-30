//! Command-line options. Parsing arguments performs no file I/O.

use std::{fs, io, path::PathBuf};

use anyhow::Context;
use clap::{Parser, ValueEnum};

/// Supported topology output formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    Mermaid,
    Dot,
    Json,
}

/// Build a network topology from LLDP or CDP neighbor reports.
#[derive(Debug, Parser)]
#[command(name = env!("CARGO_PKG_NAME"), version)]
pub struct Cli {
    /// Read the neighbor report from a file instead of standard input.
    #[arg(short, long, value_name = "PATH")]
    pub input: Option<PathBuf>,

    /// Select the topology output format.
    #[arg(short, long, value_enum, default_value_t = OutputFormat::Mermaid)]
    pub format: OutputFormat,

    /// Write the topology to a file instead of standard output.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<PathBuf>,

    /// Allow one exact, case-sensitive device ID per line. Blank lines and # comments are ignored.
    #[arg(long, value_name = "PATH")]
    pub allowlist: Option<PathBuf>,

    /// Exit with status 2 if the audit reports any violations.
    #[arg(long)]
    pub strict: bool,
}

impl Cli {
    /// Read a UTF-8 report and identify its source in any I/O error.
    pub fn read_input(&self) -> anyhow::Result<String> {
        match &self.input {
            Some(path) => fs::read_to_string(path)
                .with_context(|| format!("Failed to read input file '{}'", path.display())),
            None => io::read_to_string(io::stdin().lock()).context("Failed to read standard input"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{CommandFactory, error::ErrorKind};
    use std::path::Path;

    #[test]
    fn command_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn defaults_to_standard_streams_and_mermaid() -> Result<(), clap::Error> {
        let args = Cli::try_parse_from(["lldp-map-cli"])?;
        assert_eq!(args.input, None);
        assert_eq!(args.output, None);
        assert_eq!(args.allowlist, None);
        assert_eq!(args.format, OutputFormat::Mermaid);
        assert!(!args.strict);
        Ok(())
    }

    #[test]
    fn parses_paths_and_audit_options() -> Result<(), clap::Error> {
        let args = Cli::try_parse_from([
            "lldp-map-cli",
            "-i",
            "site A.txt",
            "-f",
            "dot",
            "-o",
            "map.dot",
            "--allowlist",
            "devices.txt",
            "--strict",
        ])?;
        assert_eq!(args.input.as_deref(), Some(Path::new("site A.txt")));
        assert_eq!(args.output.as_deref(), Some(Path::new("map.dot")));
        assert_eq!(args.allowlist.as_deref(), Some(Path::new("devices.txt")));
        assert_eq!(args.format, OutputFormat::Dot);
        assert!(args.strict);
        Ok(())
    }

    #[test]
    fn parses_long_options() -> Result<(), clap::Error> {
        let args = Cli::try_parse_from([
            "lldp-map-cli",
            "--input",
            "in.txt",
            "--format",
            "json",
            "--output",
            "map.json",
        ])?;
        assert_eq!(args.input.as_deref(), Some(Path::new("in.txt")));
        assert_eq!(args.output.as_deref(), Some(Path::new("map.json")));
        assert_eq!(args.format, OutputFormat::Json);
        Ok(())
    }

    #[test]
    fn rejects_unknown_formats() {
        let result = Cli::try_parse_from(["lldp-map-cli", "--format", "svg"]);
        assert!(matches!(result, Err(e) if e.kind() == ErrorKind::InvalidValue));
    }

    #[test]
    fn reads_all_example_reports_as_utf8() -> anyhow::Result<()> {
        for path in [
            "examples/cisco_cdp_detail.txt",
            "examples/cisco_lldp_detail.txt",
            "examples/linux_lldpctl.txt",
        ] {
            let args = Cli::try_parse_from(["lldp-map-cli", "-i", path])?;
            assert!(!args.read_input()?.trim().is_empty());
        }
        Ok(())
    }
}
