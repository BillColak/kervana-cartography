---
title: AI Service
type: component
status: verified
updated: 2026-12-25
sources: [src/ai/service.rs, src/ai/research.rs, src/ai/embeddings.rs, .env.example]
---

# AI Service

> [!summary]
> One function, `service::chat`, used by research, frameworks and steps. It tries Claude, then Gemini, then OpenAI, and
> skips a provider whose key was refused until the next start.

- Keys come from the environment, `.env` in the working folder, or `.env` in the app data folder
  ("AI keys" in the ⋮ menu opens it).
  Names: `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `OPENAI_API_KEY`. `*_MODEL` overrides a model and `OPENAI_API_BASE` the address.
- Only a refused key moves on to the next provider. Other errors go to the user, so a hiccup doesn't quietly change models.
- Answers aren't cached: whoever runs something again wants a new answer.
- "Validate niche" fills in the score and competition level. A value the user changed since the last run stays.
- Answers are checked before they are stored: `evaluate::score` rejects an analysis with missing or impossible numbers.
- An answer that comes after its niche was deleted or replaced by an import is thrown away (`db::still_there`).
- "Run all" skips a framework that got a result in the meantime, because you may have changed it by hand.
- Embeddings (Gemini or OpenAI) let prompts include related niches. The model name is part of the hash, because vectors
  from different models can't be compared, and only niches indexed by the same model are searched. The status bar says how
  many niches are indexed.
