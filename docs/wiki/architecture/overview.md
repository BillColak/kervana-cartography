---
title: Overview
type: architecture
status: verified
updated: 2026-12-25
sources: [src/main.rs, src/lib.rs, src/ui/mod.rs, src/ui/frame.rs, src/db.rs]
---

# Overview

> [!summary]
> One Rust program. `src/ui/` draws the window with egui, the other modules own the data, the files and the AI calls.
> The window is drawn again whenever something happens, straight from `App`, so there is nothing to keep in step with it.

```
click or key -> App method -> SQLite -> App fields -> next frame
                   |
                   +-> Job on a thread -> AI -> SQLite -> message back -> App::poll
```

## Window (`src/ui/`)

| File | Job |
|---|---|
| `mod.rs` | `App`: what is on screen, saving, jobs, toolbar, search, messages |
| `map.rs` | the map: drawing, dragging, linking, right-click menu |
| `sidebar.rs` | the tree and the totals |
| `note.rs` | the note panel, and the Markdown editor that the plan uses too |
| `research.rs` | AI research on one niche |
| `evaluate.rs`, `charts.rs` | table of niches, frameworks and their charts |
| `execute.rs` | the 24 steps |
| `dialogs.rs` | add, delete, profile, import, similar niches, keys |
| `frame.rs` | what the title bar did: moving, resizing, minimize, maximize, close |
| `theme.rs` | colours and fonts, light and dark |

The window has no title bar from the system. The top bar moves it, a double click there maximizes it, and minimize, maximize
and close are drawn in its corner. They stay usable while a dialog is open. The edges for resizing are ours too, because
winit leaves them out without a title bar. The Windows 11 menu with window layouts doesn't open from our maximize button:
winit has no way to ask for it.

Text is saved half a second after typing stops, and before anything that would replace it on screen (`App::flush`). When
`flush` returns false the text is not stored, and whatever wanted to replace it has to stop.

## The rest

| File | Job |
|---|---|
| `main.rs`, `lib.rs` | start-up, keys, where the database lives |
| `db.rs` | tables, niches, edges, search |
| `tree.rs` | questions about the tree: path, folding, tidy layout, totals |
| `notes.rs` | Markdown: links, properties, preview, export as one file |
| `evaluate.rs` | frameworks, scores, founder profile, 24 steps |
| `import.rs`, `export.rs` | Obsidian |
| `ai/` | providers, prompts, research, embeddings |

## Data

SQLite in `com.kervana.cartography` in the data folder of the system (`%APPDATA%`, `~/.local/share`), or wherever
`KERVANA_DB` points. A lock file next to it keeps a second window from showing an outdated map.

The first versions kept `kervana.db` in the project folder. On the first start it is copied, through SQLite so changes that are still in
its side files come along, if the app is started in that
folder or one inside it. Otherwise copy the file by hand before the first start.

- A niche has one parent. The tree is kept in `nodes.parent_id`, and `edges` mirrors it for drawing. `create_edge` moves
  the niche and refuses loops. Deleting a niche deletes everything below it.
  Older versions didn't keep the two in step. `repair_parents` fixes that at start-up.
- `nodes_fts` is the search index. Triggers keep it in step. A match in the name ranks above one in the text.
- `nodes.fit_score` is a copy for quick sorting. The truth is `framework_results` and `step_results`.
- New columns are added in `init_tables` when missing. There is no migration tool.
