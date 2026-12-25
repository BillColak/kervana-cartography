---
title: 24 Steps
type: concept
status: verified
updated: 2026-12-24
sources: [src-tauri/src/evaluate.rs, src/data/steps.json, src/features/execute/execute-page.tsx, src/features/execute/changed-since.ts]
---

# 24 Steps

> [!summary]
> Disciplined Entrepreneurship as a chain. A draft builds on the founder profile, the evaluation summaries and every
> earlier step the user accepted. Text that isn't accepted is not passed on.

- A draft lands in the editor only when the step is empty. Otherwise it is offered next to the user's own text.
- What the user writes under "What you already know" wins over the AI's guesses.
- An empty step can't be accepted. The backend checks this as well.
- When an accepted step changes, later accepted steps show "check". Editing such a step reopens it, so it has to be accepted again.
  Nothing is rewritten automatically.
