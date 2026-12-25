---
title: AI Service
type: component
status: verified
updated: 2026-12-24
sources: [src-tauri/src/ai/service.rs, src-tauri/src/ai/research.rs, src-tauri/src/ai/embeddings.rs, .env.example]
---

# AI Service

> [!summary]
> One function, `service::chat`, used by research, frameworks and steps. It tries Claude, then Gemini, then OpenAI, and
> skips a provider whose key was refused until the next start.

- Keys come from the environment, `.env` in the working folder, or `.env` in the app data folder.
  Names: `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `OPENAI_API_KEY`. `*_MODEL` overrides a model and `OPENAI_API_BASE` the address.
- Only a refused key moves on to the next provider. Other errors go to the user, so a hiccup doesn't quietly change models.
- Answers aren't cached: whoever runs something again wants a new answer.
- "Validate niche" fills in the score and competition level. A value the user changed since the last run stays.
- Answers are checked before they are stored: `evaluate::score` rejects an analysis with missing or impossible numbers.
- Embeddings (Gemini or OpenAI) let prompts include related niches. The model name is part of the hash, because vectors
  from different models can't be compared.
