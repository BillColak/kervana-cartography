---
title: All Rust
type: decision
status: verified
updated: 2026-12-25
sources: [Cargo.toml, src/ui/mod.rs]
---

# All Rust

> [!summary]
> The interface is written in Rust with egui, like the rest. The React interface in a Tauri window is gone.

**Why:** the owner wants native programs for Windows and Linux with all code in Rust. One language also means one build, one
set of tests that covers the whole app, and no layer of commands between the window and the data.

**What it cost:** the rich text editor. No editor for egui comes close, so notes and steps are plain Markdown with the
finished page next to it. The owner agreed to that. In return the app can't damage a note any more by reading and
rewriting it, which took a lot of code to prevent before.

**Why egui:** it draws everything itself, so a map with cards and lines is ordinary code, and it can be tested without opening a
window. Its limits are known: no bold font, and right-to-left text is poor.

**Decided** on 2026-12-24 by the owner.
