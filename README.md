# lldp-map-cli

Turn saved Cisco CDP, Cisco LLDP and Linux `lldpctl` reports into a port-level network map. This Rust CLI merges reciprocal observations, preserves parallel links and writes Mermaid, Graphviz DOT or JSON. Audit warnings go to standard error so you can pipe the topology into other tools.

## Quick demo

With a recent stable Rust toolchain and Cargo, run this from the repository root. No installation or network device is needed for the demo.

```sh
cargo run --locked --quiet -- -i examples/cisco_lldp_detail.txt
```

The default Mermaid output connects `access-01` to `core-01` and `app-01`. Combine all three reports to see how the tool reconciles observations from opposite ends of each link.

**PowerShell**

```powershell
Get-Content examples/cisco_cdp_detail.txt, examples/cisco_lldp_detail.txt, examples/linux_lldpctl.txt | cargo run --locked --quiet --
```

**Bash**

```bash
cat examples/cisco_cdp_detail.txt examples/cisco_lldp_detail.txt examples/linux_lldpctl.txt | cargo run --locked --quiet --
```

Six observations yield five devices and four links. Both `core-01` and `access-01` report the same uplink. The graph pairs each port with its device before merging the two observations.

```mermaid
flowchart LR
    n0["access-01"]
    n1["access-02"]
    n2["app-01"]
    n3["core-01"]
    n4["lab-sw-01"]
    n0 ---|"Gi1/0/12 ↔ enp1s0"| n2
    n0 ---|"Gi1/0/48 ↔ Gi1/0/1"| n3
    n1 ---|"Gi1/0/12 ↔ enp2s0"| n2
    n3 ---|"Gi1/0/2 ↔ Fa0/24"| n4
```

The CDP report also triggers a half-duplex warning on `core-01` port `GigabitEthernet1/0/2`. Compare the complete sample outputs in [Mermaid](tests/snapshots/topology.mmd), [DOT](tests/snapshots/topology.dot) and [JSON](tests/snapshots/topology.json).

## Install from source

Use a current stable Rust toolchain with Cargo and a linker for your platform. The project uses Rust 2024. From the directory containing `Cargo.toml`, run

```sh
cargo install --path . --locked
lldp-map-cli --version
```

Make sure Cargo's installation bin directory is on your PATH. To build without installing, use `cargo build --release --locked`. The default output is `target/release/lldp-map-cli` with an `.exe` suffix on Windows.

## Capture and export

Save plain UTF-8 detail reports. The parser detects each supported format from its command or field labels.

| Source | Command | Example |
| --- | --- | --- |
| Cisco IOS CDP | `show cdp neighbors detail` | [CDP report](examples/cisco_cdp_detail.txt) |
| Cisco IOS LLDP | `show lldp neighbors detail` | [LLDP report](examples/cisco_lldp_detail.txt) |
| Linux with lldpd | `lldpctl` | [Linux report](examples/linux_lldpctl.txt) |

For a combined capture, keep the command line and prompt before **each** report. For example, `access-01#show lldp neighbors detail` identifies both the reporting host and the start of a new block. A single report can also be read without its prompt.

```sh
lldp-map-cli -i examples/linux_lldpctl.txt -f json -o topology.json
lldp-map-cli -i examples/cisco_lldp_detail.txt -f dot -o topology.dot
```

| Option | Behavior |
| --- | --- |
| `-i, --input <PATH>` | Read a UTF-8 report. Defaults to stdin. |
| `-f, --format <FORMAT>` | Select `mermaid` (default), `dot` or `json`. |
| `-o, --output <PATH>` | Write to a file, replacing existing output. Defaults to stdout. |
| `--allowlist <PATH>` | Check remote device IDs against a UTF-8 file. |
| `--strict` | Return status 2 after writing the topology if there are findings. |
| `-h, --help` / `-V, --version` | Show help or the installed version. |

JSON contains ordered `nodes` and `edges` arrays. Each endpoint links its `node` to a node ID and includes its `port`. Each edge lists the observed `protocols`. IDs are assigned within a graph and may change when devices are added or removed.

## Audit behavior

Checks run on individual observations before deduplication. Each warning includes the first line number of its record. The checks cover missing local ports, missing device IDs, missing remote ports, explicitly reported half-duplex operation and devices outside the optional allowlist.

For a reproducible policy check, save these two lines as `allowed.txt` in the repository root.

```text
access-01
access-02
```

```sh
lldp-map-cli -i examples/linux_lldpctl.txt --allowlist allowed.txt --strict
lldp-map-cli -i examples/cisco_cdp_detail.txt --strict -f json
```

The first command succeeds. Remove `access-02` from the allowlist to trigger `DeviceNotAllowed`. The second command returns status 2 and still emits valid JSON. Its warning appears on stderr.

```text
warning[line 22] HalfDuplex: Half-duplex reported on the link at "GigabitEthernet1/0/2"
```

Allowlist matching is exact and case-sensitive after trimming surrounding whitespace. Blank lines and lines beginning with `#` after trimming are ignored. An empty list denies every named neighbor. Omitting the option disables this check. A missing device ID produces its own finding.

| Exit status | Meaning |
| --- | --- |
| `0` | Success, including warnings in normal mode. |
| `1` | Input, parsing, rendering or file operation failed. |
| `2` | Strict audit findings or invalid CLI arguments. Use stderr to distinguish them. |

## Scope and limitations

- The CLI processes saved text offline. It does not poll devices, change configurations or verify physical connectivity. It reads the full input into memory.
- Only the three detail formats above are supported. Summary tables, localized labels and vendor-specific variants may yield incomplete results.
- Reports without a recognizable local hostname share one anonymous local node. Keep prompts when combining devices to avoid merging unrelated hosts.
- Device names are case-sensitive. Short hostnames and fully qualified names remain separate. Known Cisco port prefixes such as `GigabitEthernet` and `Gi` are normalized for graph matching.
- If the remote name is missing, a chassis ID can identify the node. Without either identifier the observation produces no edge. Missing ports appear as `?` in diagrams and `null` in JSON.
- Advertised duplex capabilities do not establish the active mode. A clean audit cannot confirm duplex settings that the report omits.

## Verify the build

```sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

The suite checks parser recovery, reciprocal links, parallel links, audit policies, process exit codes and [output snapshots](tests/snapshots). It also compares all three formats across all 720 permutations of the six sample observations.
