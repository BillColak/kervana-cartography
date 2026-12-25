<img src="public/icon.svg" alt="" width="96">

# Kervana Cartography

A desktop app for finding a market niche that suits you, and planning the business around it.

- **Explore:** draw your markets as a map, from broad to narrow. AI suggests sub-niches, pain points and a first validation.
- **Evaluate:** run a niche through nine business frameworks (SWOT, VRIO, Porter, market size and more). You get a
  founder-market fit score, based on your own skills, money and time. Every rating can be changed.
- **Execute:** plan the business in the 24 steps of Disciplined Entrepreneurship. Each draft builds on the steps you accepted.

Your map stays on your computer in a SQLite file. When you use an AI feature, the niche, related notes and your profile
are sent to the AI provider you chose. Its numbers are estimates: it can't look things up.

Works with Obsidian: import a `.canvas` with its notes, and export everything back as a new folder.

## Run it

You need [Bun](https://bun.sh) and the [Tauri requirements](https://tauri.app/start/prerequisites/) (Rust and, on Windows, WebView2).

```bash
bun install
bun run tauri
```

For the AI features, copy `.env.example` to `.env` and fill in at least one key: Claude, Gemini or OpenAI. If a key is
refused, the next provider is used.

To build an installer: `bun run tauri:build`.

## Shortcuts

| Keys | Does |
|---|---|
| Ctrl+N | add a niche |
| Ctrl+F | search |
| Ctrl+E | open or close the note |
| Ctrl+R | open or close research |
| Ctrl+L | fit the map to the window |
| Ctrl+\ | show or hide the sidebar |
| Delete | delete the selected niche, after asking |

## Work on it

[AGENTS.md](AGENTS.md) has the commands and rules, and [the wiki](docs/wiki/Home.md) explains how it fits together.

## License

MIT
