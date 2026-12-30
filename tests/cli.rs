use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lldp-map-cli"))
}

#[test]
fn strict_changes_status_without_changing_output() -> anyhow::Result<()> {
    let mut cmd = cli();
    cmd.args(["-i", "examples/cisco_cdp_detail.txt", "-f", "json"]);
    let normal = cmd.output()?;
    let strict = cmd.arg("--strict").output()?;
    assert_eq!(normal.status.code(), Some(0));
    assert_eq!(strict.status.code(), Some(2));
    assert_eq!(normal.stdout, strict.stdout);
    assert_eq!(normal.stderr, strict.stderr);
    assert!(String::from_utf8(strict.stderr)?.contains("HalfDuplex"));
    let json: serde_json::Value = serde_json::from_slice(&strict.stdout)?;
    assert_eq!(json["edges"].as_array().map(Vec::len), Some(2));
    Ok(())
}

#[test]
fn stdin_with_missing_fields_returns_two_in_strict_mode() -> io::Result<()> {
    let mut child = cli()
        .arg("--strict")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("missing input pipe"))?
        .write_all(b"Local Intf: Gi1\nSystem Name: ")?;
    let result = child.wait_with_output()?;
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.starts_with(b"flowchart LR"));
    let warnings = String::from_utf8_lossy(&result.stderr);
    assert_eq!(warnings.matches("MissingDeviceId").count(), 1);
    assert_eq!(warnings.matches("MissingRemotePort").count(), 1);
    Ok(())
}

#[test]
fn allowlist_controls_strict_status_and_file_output() -> io::Result<()> {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let list = dir.join("allowed.txt");
    let output = dir.join("graph.dot");
    fs::write(&list, "access-01\naccess-02\n")?;
    let mut cmd = cli();
    cmd.args([
        "--strict",
        "--input",
        "examples/linux_lldpctl.txt",
        "--format",
        "dot",
        "--allowlist",
    ])
    .arg(&list)
    .arg("--output")
    .arg(&output);
    let ok = cmd.output()?;
    assert_eq!(ok.status.code(), Some(0));
    assert!(ok.stdout.is_empty() && ok.stderr.is_empty());
    assert!(fs::read_to_string(&output)?.starts_with("graph topology"));
    fs::write(&list, "access-01\n")?;
    let denied = cmd.output()?;
    assert_eq!(denied.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&denied.stderr).contains("access-02"));
    fs::remove_file(list)?;
    fs::remove_file(output)
}

#[test]
fn io_and_parse_failures_return_one_and_preserve_inputs() -> io::Result<()> {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("source.txt");
    let sample = include_str!("../examples/linux_lldpctl.txt");
    fs::write(&path, sample)?;
    for arg in ["--input", "--allowlist"] {
        let mut cmd = cli();
        if arg == "--allowlist" {
            cmd.args(["-i", "examples/cisco_cdp_detail.txt"]);
        }
        let result = cmd
            .arg("--strict")
            .arg(arg)
            .arg("examples/missing-input.txt")
            .output()?;
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
    }
    let same = cli().arg("-i").arg(&path).arg("-o").arg(&path).output()?;
    assert_eq!(same.status.code(), Some(1));
    assert_eq!(fs::read_to_string(&path)?, sample);
    fs::write(&path, "unrecognized text")?;
    let bad = cli().arg("--strict").arg("-i").arg(&path).output()?;
    assert_eq!(bad.status.code(), Some(1));
    assert!(bad.stdout.is_empty());
    fs::remove_file(path)
}
