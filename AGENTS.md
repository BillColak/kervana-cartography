# AGENTS.md

Kervana Cartography is a desktop app for finding a market niche that suits you. It has three modes: **Explore**
(a map of markets and niches), **Evaluate** (nine business frameworks and a founder-market fit score) and **Execute**
(a plan in 24 steps). One Rust program with egui and SQLite, for Windows and Linux. No web view, no JavaScript.

It is a market cartography tool. Leave out features that don't help with mapping, judging or planning a market.

## Rules

1. **Wiki first.** Read `docs/wiki/Home.md` and the pages you touch before changing code. Update them in the same branch.
2. **Work through issues and pull requests** as described in `docs/wiki/workflows/agent-pipeline.md`. Another model
   reviews what you wrote. The owner merges.
3. **This repo is public.** No keys, no databases, no notes from the owner's private vault, not even as examples.
4. Find code by meaning with `node .agents/tools/semantic-search/search.js "query"` (set up once, see the skill in
   `.agents/skills/semantic-search/`).

## Commands

```bash
cargo run                      # the app, on your real map
cargo test                     # everything, the whole window included
cargo build --release          # target/release/kervana
cargo test --test live -- --ignored --nocapture   # asks the real AI, costs a few cents
```

## Before you finish

```bash
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

For changes on screen, save pictures with `SHOTS=<folder> cargo test --test window` and look at them, in light and dark.
Then use the real app with a throwaway database: see `docs/wiki/workflows/development.md`.

## Conventions

- `src/ui/` draws and handles input. Everything else works without a window and has its tests in the same file.
- A change goes to the database first and then on screen. `App::change` and `App::add` in `src/ui/mod.rs` do both.
- Every failure reaches the user through `App::check`. Don't drop a `Result`.
- Anything slow, such as the AI, is a `Job` on its own thread. The window never waits.
- Frameworks and steps are defined once, in `data/*.json`.
- AI text is always shown as an estimate, and never overwrites something the user wrote without asking.
- Colours come from `src/ui/theme.rs`. A button with only an icon needs a name (`icon_button`).
- `eframe`, `egui_extras`, `egui_commonmark`, `egui-phosphor` and `egui_kittest` are upgraded together.
