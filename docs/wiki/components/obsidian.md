---
title: Obsidian Import and Export
type: component
status: verified
updated: 2026-12-24
sources: [src-tauri/src/import.rs, src-tauri/src/export.rs, src/features/import/import-dialog.tsx]
---

# Obsidian Import and Export

> [!summary]
> A `.canvas` file and the notes it links to become a map. Exporting writes a new folder and never touches existing notes.

- **Import, adding:** niches keep their canvas ids, so a second import only adds what is new and keeps your edits.
- **Import, replacing:** empties the app first, in one transaction. If it fails, nothing is lost. The map is laid out again
  afterwards, because cards are taller here than in Obsidian.
- Tags, pain points and audiences are read from the notes. Colours follow the canvas.
- **Export:** `Kervana Export <date and time>/` with one note per niche, evaluations and accepted steps included, and
  `Market Map.canvas`.
