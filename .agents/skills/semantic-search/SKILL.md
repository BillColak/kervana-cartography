---
name: semantic-search
description: Search the local codebase semantically using vector embeddings (LanceDB). Use when trying to locate code snippets based on concepts rather than exact string matches.
---

# Semantic Search Skill

This skill allows you to search the entire repository semantically using vector embeddings. This is particularly useful when you don't know the exact keyword, but you know what a function or concept does.

## Graphify vs Semantic Search
This repo may contain two major tools for understanding the codebase: `graphify` and `semantic-search`. 

**When to use Semantic Search (`search.js`):**
- When you are trying to **find specific code snippets or files** based on a conceptual query.
- When you don't know the exact keyword to `grep` for.
- You are looking for a **needle in a haystack**.

**When to use Graphify (if `GRAPH_REPORT.md` exists):**
- When you need to understand the **architecture** or **dependencies** of the system.
- When you are planning a large refactor and need to know the "blast radius" of a change.
- You are looking at the **forest, not the trees**.

## How it works
This tool runs a local embedding model (`Xenova/all-MiniLM-L6-v2`) via Transformers.js and searches against a local LanceDB vector database stored in `.agents/lancedb/`.

It sends no code anywhere: the only network use is downloading the model (~25 MB) on the first run.

## Usage

You can use the search tool by running the following command in the terminal from the project root:

```bash
node .agents/tools/semantic-search/search.js "your search query here"
```

## Maintenance (Re-indexing)
If the code has changed significantly and you cannot find what you are looking for, you can re-index the repository.

To re-index:
```bash
cd .agents/tools/semantic-search
npm run index
```
