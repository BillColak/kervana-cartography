---
title: Obsidian Import and Export
type: component
status: verified
updated: 2026-12-25
sources: [src/import.rs, src/export.rs, src/ui/dialogs.rs]
---

# Obsidian Import and Export

> [!summary]
> A `.canvas` file and the notes it links to become a map. Exporting writes a new folder and never touches existing notes.

- **Import, adding:** niches keep their canvas ids, so a second import only adds what is new and keeps your edits.
  New niches go next to their parent, or below the map, never on top of cards that are already there.
- **Import, replacing:** the map becomes equal to the canvas. Niches that aren't in it are deleted. The others take over
  its text but keep their evaluations, research and plans, because a canvas can't hold those. It is one transaction, so
  if it fails nothing is lost. It doesn't start when a note can't be read, because a wrong vault folder would trade real
  work for empty boxes. The map is laid out again afterwards, because cards are taller here than in Obsidian.
- "Replace everything" is only ticked from the start while the map is the untouched starter map (`seed::untouched`). That is
  checked again during the import, under the same lock.
- Paths and links that lead out of the vault are not read. A connection that would close a circle is left out.
- Tags, pain points and audiences are read from the notes. Colours follow the canvas.
- **Export:** `Kervana Export <date and time>/` with one note per niche, evaluations and accepted steps included, and
  `Market Map.canvas`. Results stand between two marks (`%% kervana-results %%` and `%% kervana-results-end %%`). An import
  skips what is between them and keeps what you wrote around them. Exports from before 25 December 2026 have no end mark, so
  text below their results is not imported. The canvas also holds each niche's real name, because a file name can't have
  every character. It counts as long as the note still has the file name it was exported with, so renaming the file renames
  the niche. Tags, pain points and audiences added in the app are written into the note.
- **An export is not a full backup.** Evaluations go along as text only. To back up everything, copy `kervana.db`.
