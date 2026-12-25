---
title: Map and Notes
type: component
status: verified
updated: 2026-12-25
sources: [src/ui/map.rs, src/ui/note.rs, src/notes.rs, src/tree.rs]
---

# Map and Notes

> [!summary]
> The map draws the stored tree. A note is plain Markdown with the finished page next to it, so the app never rewrites
> what you typed.

## Map

- Left to right, because the tree is wide: with 74 niches a top-down map was too small to read.
- Zoomed far out, only the names of the big markets are drawn, at a fixed size. A name that would cover another is left out.
- Lines leave a card on the side that faces the other card.
- Folding is stored on the niche (`collapsed`). Folded niches move along when their branch is dragged.
- Picking a niche outside the map (search, sidebar, a link) brings it into view. Clicking it on the map doesn't move anything.
- Card heights are measured once per change (`App::measure`), because the tidy layout and the lines need them too.

## Notes

- Notes stay Markdown in the database, so they can go back to Obsidian. Properties at the top (`---`) are kept apart and
  put back unchanged.
- `markdown_editor` shows text and page side by side from 620 wide, and one of the two below that.
- egui has no bold font here: bold is a stronger colour, and normal text is a little lighter to make that visible.
- A save that fails says so below the note. Then nothing takes the text off the screen: not another niche or mode, not an
  import, not closing the window. The user keeps it or discards it.
- When the map or a niche can't be read, the app shows only that and "Try again" (`App::unread`). What is in memory can be
  old then, and saving from it would overwrite newer work.
- Every text field that belongs to a niche or step has its own id. egui keeps the undo history per id, so with a shared one
  Ctrl+Z would put the text of one niche in another. The id includes `created_at`: an import can bring back an id that was
  used before, and `db::born` never gives out the same time twice.
- The side panel draws in a frame of its own. Content that is too wide would otherwise push it off the screen.
