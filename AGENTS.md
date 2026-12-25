# AGENTS.md

Kervana Cartography is a desktop app for finding a market niche that suits you. It has three modes: **Explore**
(a map of markets and niches), **Evaluate** (nine business frameworks and a founder-market fit score) and **Execute**
(a plan in 24 steps). Tauri v2 (Rust, SQLite) with React, TypeScript and Vite.

It is a market cartography tool. Leave out features that don't help with mapping, judging or planning a market.

## Rules

1. **Wiki first.** Read `docs/wiki/Home.md` and the pages you touch before changing code. Update them in the same branch.
2. **Work through issues and pull requests** as described in `docs/wiki/workflows/agent-pipeline.md`. Another model
   reviews what you wrote. The owner merges.
3. **This repo is public.** No keys, no databases, no notes from the owner's private vault, not even as examples.
4. Find code by meaning with `node .agents/tools/semantic-search/search.js "query"` (set up once, see the skill in
   `.agents/skills/semantic-search/`).

## Commands

Use **bun**, not npm or yarn.

```bash
bun install
bun run tauri           # the whole app
bun dev                 # interface only, port 1420; every backend call fails without Tauri
bun run test:run        # interface unit tests
bun run test:e2e        # interface in a browser with a stand-in backend (first: bunx playwright install chromium)
cargo test --manifest-path src-tauri/Cargo.toml
bun run build           # typecheck and bundle
```

## Before you finish

```bash
bunx tsc --noEmit && bun run test:run && bun run test:e2e
cargo test --manifest-path src-tauri/Cargo.toml
```

For changes on screen, also use the real app with a throwaway database:
see `docs/wiki/workflows/development.md`.

## Conventions

- `@/` means `src/`. Biome formats: double quotes, semicolons, 2 spaces, 100 columns.
- Features live in `src/features/<name>/`. Don't edit `src/components/ui/` (shadcn).
- The interface talks to Rust only through `src/actions/`.
- Things a user can do to a niche from several places go in `src/lib/node-actions.ts`: save first, then update the screen.
- Every failure reaches the user through `useErrorStore`. No silent `catch`.
- Frameworks and steps are defined once, in `src/data/*.json`, and read by both sides.
- AI text is always shown as an estimate, and never overwrites something the user wrote without asking.
