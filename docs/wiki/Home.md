---
title: Kervana Wiki
type: index
status: verified
updated: 2026-12-24
sources: [AGENTS.md]
---

# Kervana Wiki

> [!summary]
> What the code can't tell you by itself: how the parts fit, why they are that way, and how work gets done.

## Start here

- [Overview](architecture/overview.md): the two halves of the app and how data flows
- [Development](workflows/development.md): run it, test it, try it without touching real data
- [Agent pipeline](workflows/agent-pipeline.md): issues, branches, reviews by another model

## Components

- [Map and notes](components/map-and-notes.md)
- [AI service](components/ai-service.md)
- [Obsidian import and export](components/obsidian.md)

## Concepts

- [Fit score](concepts/fit-score.md): what each framework measures and how the numbers add up
- [24 steps](concepts/24-steps.md): how each step builds on the accepted ones

## Decisions

- [One job](decisions/one-job.md): what belongs in this app and what does not
- [Estimates, not facts](decisions/estimates-not-facts.md)

## Open work

- GitHub issues, and [the backlog](../todo/backlog.md) for small ideas

## Keeping it true

A page says `verified` when somebody read the code it describes on the `updated` date, otherwise `draft`. `sources` lists
that code. When you change the code, change the page in the same branch. Older design documents in `docs/` describe
plans, not the app as it is.
