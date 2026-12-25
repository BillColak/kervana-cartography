---
title: Map and Notes
type: component
status: verified
updated: 2026-12-24
sources: [src/features/canvas/market-canvas.tsx, src/features/canvas/auto-layout.ts, src/features/editor/plate-editor.tsx, src/lib/notes.ts, src/lib/tree.ts]
---

# Map and Notes

> [!summary]
> The map draws the stored tree. The note editor turns markdown into rich text and back, and must never change a note
> that was only looked at.

## Map

- Left to right, because the tree is wide: with 74 niches a top-down map was too small to read.
- Folding is stored on the niche (`collapsed`). Folded niches move along when their branch is dragged.
- React Flow's measured sizes are kept between updates. Without them the cards blink on every edit.
- Picking a niche outside the map (search, sidebar, a link) brings it into view. Clicking it on the map doesn't move anything.

## Notes

- Notes stay markdown in the database, so they can go back to Obsidian.
- `PlateEditor` loads text once. To load other text, give it a new `key`.
- It saves half a second after typing stops, and when it closes.
- The editor reports changes of its own while opening. They are compared with the opening text and ignored.
- `tidyMarkdown` undoes two habits of the markdown writer: escaped `[[wiki links]]`, and an invisible character for each
  empty line, which made empty steps count as written.
- Markdown the editor can't read is shown as plain text and can't be edited, so nothing gets lost.
