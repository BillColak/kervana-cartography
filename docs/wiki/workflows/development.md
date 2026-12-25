---
title: Development
type: workflow
status: verified
updated: 2026-12-25
sources: [Cargo.toml, tests/window.rs, tests/live.rs, src/lib.rs, .github/workflows/check.yml]
---

# Development

> [!summary]
> `cargo run` runs the app on your real map. Set `KERVANA_DB` to try things on a throwaway one.

## Try things without touching real data

PowerShell: `$env:KERVANA_DB = "$env:TEMP\kervana-test.db"; cargo run`

Linux: `KERVANA_DB=/tmp/kervana-test.db cargo run`

## Tests

| What | Where | Catches |
|---|---|---|
| Unit | `src/**/*.rs` | storage, scores, tree, notes, import, export, prompts |
| Window | `tests/window.rs` | the whole app: clicks, drags and typing, with a stand-in AI server and no visible window |
| Live | `tests/live.rs` | that the real AI still answers in the shape we expect. Only runs when asked for |

- `SHOTS=<folder> cargo test --test window` saves a picture of every step. Tests don't notice that something looks wrong,
  so look at them.
- `real_vault` in `tests/window.rs` does the same with your own Obsidian map. Long names and long notes break layouts that
  short test data doesn't. Keep those pictures out of this repo.
- The window tests draw with the graphics card, so GitHub runs them without `SHOTS`.

## Building for Linux from Windows

Build inside WSL, with `CARGO_TARGET_DIR` on the Linux side. The window opens through WSLg.

A clean release build took 48 s in WSL and 1 m 39 s on Windows, on the owner's PC in December 2026. Keeping the source on
the Linux side made no difference. WSL builds the Linux program, though, not `kervana.exe`, so build the Windows app on
Windows: after the first build, a change takes seconds.
