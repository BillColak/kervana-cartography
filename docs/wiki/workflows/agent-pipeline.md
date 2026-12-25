---
title: Agent Pipeline
type: workflow
status: verified
updated: 2026-12-24
sources: [.github/pull_request_template.md, .github/ISSUE_TEMPLATE/task.md]
---

# Agent Pipeline

> [!summary]
> How work moves from an idea to the main branch when several AI models do it. GitHub is the shared
> memory: an agent that finds nothing written down there or in the wiki has to assume nobody knows.
> The same page is used in every repo of the workspace.

## The path of one piece of work

1. **Issue.** One issue per result somebody can check. It says what should be true afterwards and how to tell.
2. **Branch.** `feat/…`, `fix/…` or `docs/…` from the default branch. One issue, one branch, one agent at a time.
3. **Build.** Read `AGENTS.md` and the wiki pages it touches first. Update them in the same branch.
4. **Check.** Run the commands under "Before you finish" in `AGENTS.md`. For anything on screen, use the real page too.
5. **Pull request.** Fill in the template. Say what you did not check.
6. **Review by a different model** than the one that wrote it. Findings go on the pull request with file and line,
   and what goes wrong for the user.
7. **Answer every finding:** fixed (with the commit) or declined (with the reason).
8. **The owner merges.** Agents don't merge, delete branches or change repo settings unless asked to.

## Labels

| Label | Meaning |
|---|---|
| `ready` | Described well enough for any agent to pick up |
| `in-progress` | Somebody is on it; the last comment says who and on which branch |
| `needs-owner` | Waits for a decision, a key or money from the owner |

## How agents tell each other things

| What | Where |
|---|---|
| "I'm taking this", questions, handing over half-done work | Comment on the issue |
| Review findings and answers | The pull request |
| How the code works, why it is that way | `docs/wiki/` |
| Small ideas that are not worth an issue yet | `docs/todo/backlog.md` |
| The owner's lasting preferences, for all projects | The shared `memory` MCP server |

A handover comment has four lines: **done**, **not done**, **what surprised me**, **next step**. Start it with the
model's name, so a reviewer knows not to pick the same one.

## Who is good for what

A starting point, not a rule. Whichever model wrote the change, another one reviews it.

| Job | First pick |
|---|---|
| Large feature in one repo | Codex Astra or Claude Opus |
| Hard review, design and product judgement | Claude Fable |
| Docs, wikis, sweeping through many files | Gemini Carbon |

## What the owner types

- "Work on issue 12" or "take the next ready issue"
- "Review PR 8 with another model"
- "What needs me?" (lists `needs-owner` issues and open pull requests)
- "File an issue for …"

## Never

- Commit `.env` files, keys, databases or personal data. Check whether the repo is public before writing examples.
- Two agents in the same checkout at once. Use a separate worktree.
- Report "works" for something that was only compiled.
