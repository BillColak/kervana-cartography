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
  New niches go next to their parent, or below the map, never on top of cards that are already there.
- **Import, replacing:** the map becomes equal to the canvas. Niches that aren't in it are deleted. The others take over
  its text but keep their evaluations, research and plans, because a canvas can't hold those. It is one transaction, so
  if it fails nothing is lost. The map is laid out again afterwards, because cards are taller here than in Obsidian.
- Paths that lead out of the vault are not read. A connection that would close a circle is left out.
- Tags, pain points and audiences are read from the notes. Colours follow the canvas.
- **Export:** `Kervana Export <date and time>/` with one note per niche, evaluations and accepted steps included, and
  `Market Map.canvas`. Tags, pain points and audiences added in the app are written into the note.
- **An export is not a full backup.** Evaluations go along as text only. To back up everything, copy `kervana.db`.
