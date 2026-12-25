---
title: Fit Score
type: concept
status: verified
updated: 2026-12-24
sources: [src-tauri/src/evaluate.rs, src/data/frameworks.json, src/lib/score.ts]
---

# Fit Score

> [!summary]
> The AI fills in a framework, code turns it into 0 to 100, and the fit score is the weighted average of the frameworks
> finished so far. The AI never gives the score itself, so the same ratings always give the same number.

| Framework | Weight | How it scores |
|---|---|---|
| SWOT | 15 | share of the total impact that is strengths and opportunities |
| VRIO | 15 | the best single resource: valuable 40, also rare 65, also hard to copy 80, also ready to use 100 |
| Porter's Five Forces | 10 | weak forces score high |
| TAM / SAM / SOM | 10 | obtainable yearly revenue on a log scale, $10k = 0, $10M = 100 |
| Barriers | 10 | best at 3 out of 10: with no barrier at all, everyone else gets in too |
| Jobs to Be Done | 15 | importance plus unmet need of the three best jobs |
| Blue Ocean | 10 | average distance from what the industry offers, 6 points = 100 |
| BCG | 5 | market growth up to 70, relative share up to 30 |
| Lean Canvas | 0 | a worksheet: filled boxes say nothing about whether the niche is good |
| 24 Steps | 10 | counts as 100 once all 24 are accepted, before that not at all |

Scores of two niches compare fairly only when they rest on the same frameworks, so the number of frameworks is always shown
next to the score. With fewer than five, the app says "Too early to tell" instead of strong or weak.

After a change to the weights, `refresh_scores` works out every stored score again when the app starts.

The user can change every rating. The score follows, and the analysis is marked as edited.

**Known weakness:** Blue Ocean scores high easily, because the AI draws "you" as different as it can. One real run gave 100
for a niche that scored 50 overall.
