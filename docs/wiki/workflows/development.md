---
title: Development
type: workflow
status: verified
updated: 2026-12-24
sources: [package.json, playwright.config.ts, e2e/tauri-mock.ts, src-tauri/src/main.rs, .github/workflows/check.yml]
---

# Development

> [!summary]
> `bun run tauri` runs the app on your real map. Set `KERVANA_DB` to try things on a throwaway one.

## Try things without touching real data

PowerShell:

```powershell
$env:KERVANA_DB = "$env:TEMP\kervana-test.db"; bun run tauri
```

An agent can also drive the real window on Windows. Start the app with
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`, then connect with Playwright's
`chromium.connectOverCDP("http://localhost:9222")`.

## Tests

| What | Where | Catches |
|---|---|---|
| Rust | `src-tauri/src/*.rs` | storage, scores, import, export, prompts |
| Unit | `src/**/__tests__` | stores, tree, notes, layout |
| Browser | `e2e/` | the whole interface against `tauri-mock.ts` |

The stand-in backend throws on a command it doesn't know, so a new Tauri command needs a line there. It does not prove that
the Rust side works: check that in the app.

GitHub runs all three on every pull request (`.github/workflows/check.yml`).
