---
title: Overview
type: architecture
status: verified
updated: 2026-12-24
sources: [src/app/App.tsx, src/lib/store.ts, src-tauri/src/main.rs, src-tauri/src/db.rs]
---

# Overview

> [!summary]
> A React interface in a Tauri window. Rust owns the database, the files and every AI call. The interface never sees
> an API key.

```
component -> src/lib/node-actions.ts or a store -> src/actions/* -> Tauri command -> SQLite / AI
                                                                        |
component <- Zustand store <------------------ saved record ------------+
```

## Interface

| Store | Holds |
|---|---|
| `lib/store.ts` | niches, edges, selection, mode, open panels |
| `lib/research-store.ts` | research running and its results |
| `lib/evaluate-store.ts` | evaluations, analyses running, founder profile |
| `lib/error-store.ts` | messages shown at the bottom right |

Work in progress lives in the stores, so it survives switching between modes.

## Backend

| File | Job |
|---|---|
| `main.rs` | start-up, where the database lives, simple commands |
| `db.rs` | tables, niches, edges, search |
| `evaluate.rs` | frameworks, scores, founder profile, 24 steps |
| `import.rs`, `export.rs` | Obsidian |
| `ai/` | providers, prompts, research, embeddings |

## Data

SQLite in the app data folder (`com.kervana.cartography`), or wherever `KERVANA_DB` points. The path is printed at
start-up. An older version kept `kervana.db` in the folder it was started from. It is copied over once, but only if the new
version is first started from that same folder. Otherwise copy the file by hand before the first start.

- A niche has one parent. The tree is kept in `nodes.parent_id`, and `edges` mirrors it for drawing. `create_edge` moves
  the niche and refuses loops. Deleting a niche deletes everything below it.
  Older versions didn't keep the two in step. `repair_parents` fixes that at start-up.
- `nodes_fts` is the search index. Triggers keep it in step. A match in the name ranks above one in the text.
- `nodes.fit_score` is a copy for quick sorting. The truth is `framework_results` and `step_results`.
- New columns are added in `init_tables` when missing. There is no migration tool.
