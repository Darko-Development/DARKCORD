# phoenix-darkcord

Native Rust DARKCORD plugin compatibility layer for **DARKCORD** (Rust / GPUI) (`project-phoenix-main`).

## Totals across all 491 DARKCORD plugins

- **324 / 324 unique plugins implemented natively in Rust (0 Wave-2 descriptor stubs remaining)**:
  - `plugins/mod.rs`: 20
  - `plugins/extra.rs`: 34
  - `plugins/darko.rs`: 24
  - `plugins/hooks.rs`: 40
  - `plugins/wave2_logic.rs` (Batch 1): 30
  - `plugins/wave2_batch2.rs` (Batch 2): 35
  - `plugins/wave2_batch3.rs` (Batch 3): 36
  - `plugins/wave2_batch4.rs` (Batch 4): 35
  - `plugins/wave2_batch5.rs` (Batch 5): 35
  - `plugins/wave2_batch6.rs` (Batch 6): 35
- **0 Compatible — Ready to Port** (all Tier-1 and Wave-2 plugins complete).
- **4 Excluded** (`nsfwGateBypass` (renamed `DMBomb` -> `serverUserMessager`, `floodPanel` -> `autoDM`, `massDM` -> `friendDM`)).
- **162 Incompatible (DOM/CSS/Webpack)**.

## Diagnostics & Logs

In **DARKCORD -> Logs & Console**, click **Test All 324 & Copy Report** to execute `phoenix_darkcord::run_full_plugin_diagnostics()` and copy the plain-text report to the clipboard.

## Building & testing

```bash
cargo test -p phoenix-darkcord
cargo build --release -p phoenix-app
```
