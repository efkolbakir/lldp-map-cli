//! CLI boundary for reading reports, emitting the topology and reporting diagnostics.

use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use anyhow::{Context, Result, ensure};
use clap::Parser;
use lldp_map_cli::{
    audit::{Allowlist, audit},
    cli::Cli,
    graph::Graph,
    parser,
    render::render,
};

fn write_file(path: &Path, cli: &Cli, text: &str) -> Result<()> {
    if path.try_exists()? {
        let target = path.canonicalize()?;
        for source in cli.input.iter().chain(&cli.allowlist) {
            ensure!(
                source.canonicalize()? != target,
                "Output would overwrite '{}'",
                source.display()
            );
        }
    }
    // Stage alongside the destination so a failed write leaves existing data intact.
    let temp = path.with_file_name(format!(".lldp-map-{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = file
        .write_all(text.as_bytes())
        .and_then(|_| file.sync_all());
    drop(file);
    if let Err(error) = result.and_then(|_| fs::rename(&temp, path)) {
        let _ = fs::remove_file(&temp);
        return Err(error.into());
    }
    Ok(())
}

fn run(cli: Cli) -> Result<ExitCode> {
    let input = cli.read_input()?;
    let report = parser::parse(&input).context("Failed to parse neighbor report")?;
    let list = cli
        .allowlist
        .as_ref()
        .map(|path| {
            let text = fs::read_to_string(path)
                .with_context(|| format!("Failed to read allowlist '{}'", path.display()))?;
            Ok::<_, anyhow::Error>(Allowlist::parse(&text))
        })
        .transpose()?;
    let findings = audit(&report, list.as_ref());
    let topology = render(&Graph::from_neighbors(&report.neighbors), cli.format)?;
    if let Some(path) = &cli.output {
        write_file(path, &cli, &topology)
            .with_context(|| format!("Failed to write output '{}'", path.display()))?;
    } else {
        let mut out = io::stdout().lock();
        out.write_all(topology.as_bytes())
            .context("Failed to write standard output")?;
        out.flush().context("Failed to flush standard output")?;
    }
    let mut err = io::stderr().lock();
    for finding in &findings {
        writeln!(
            err,
            "warning[line {}] {:?}: {}",
            finding.source_line, finding.code, finding.message
        )?;
    }
    Ok(if cli.strict && !findings.is_empty() {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    })
}

fn main() -> Result<ExitCode> {
    run(Cli::parse())
}
