# wattcheck

USB-C cable analyzer and e-marker inspector for **macOS Apple Silicon**, built with Rust and [Rune](https://github.com/anomalyco/rune).

wattcheck reads Apple’s IOKit USB-PD snapshots (`IOPortTransportStateCC`, SOP′ cable identity VDOs, charger PDO/RDO when present), decodes e-marker capabilities, compares them to a jacket wattage you choose, and keeps a local cable log.

## Workspace layout

| Crate | Role |
| --- | --- |
| `crates/wattcheck-core` | Pure Rust: plist/`ioreg` parsing, USB PD VDO/PDO decoding, verdict engine, `~/.config` / Application Support cable log |
| `crates/wattcheck-app` | Rune desktop UI (`wattcheck` binary) — **own Cargo workspace** with Rune pins/patches matching [cloudboy-jh/haste](https://github.com/cloudboy-jh/haste) |

Core tests run from the repo root:

```bash
cargo test
cargo test -p wattcheck-core -- --nocapture
```

## Run the UI (macOS)

```bash
cd crates/wattcheck-app
cargo run --profile preview
```

Demo fixtures (no cable / off-Mac smoke):

```bash
cargo run --profile preview -- --demo
```

JSON snapshot to stdout:

```bash
cargo run --profile preview -- --dump-json
cargo run --profile preview -- --demo --dump-json
```

## Debug raw IOKit on macOS

```bash
ioreg -a -r -c IOPortTransportStateCC
ioreg -a -r -w0 -c IOPortTransportComponentCCUSBPDSOPp
system_profiler SPPowerDataType -json
```

**Quirk:** macOS often exposes a cable’s SOP′ e-marker only when something (charger or USB-C device) is attached to the far end of the cable. If a port looks empty, attach a load on the other side and hit **Refresh**.

## Cable log

Saved to:

- macOS: `~/Library/Application Support/wattcheck/cables.json`
- elsewhere: `~/.config/wattcheck/cables.json`

## Linux / CI note

`wattcheck-core` builds and tests cleanly on Linux. The Rune app workspace uses the same `winit` / `parley_engine` / `wgpu-hal` / `naga` git patches as haste; some Linux Cargo versions refuse the `parley_engine` git patch because that crate is vendored under `vendor/parley_engine` inside the Rune repo. Build the UI on macOS with the same toolchain you use for haste, or drop the `parley_engine` patch line locally if your Cargo errors on it.

## License

MIT (see repository defaults).