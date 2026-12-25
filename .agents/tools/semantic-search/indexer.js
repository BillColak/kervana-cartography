import { execFileSync } from "node:child_process";
import fs from "node:fs/promises";
import path from "node:path";
import * as lancedb from "@lancedb/lancedb";
import { DB_PATH, ROOT, TABLE, embedder } from "./shared.js";

// Adjust for your repository.
const EXTENSIONS = /\.(ts|tsx|js|jsx|mjs|cjs|astro|vue|svelte|md|mdx|py|go|rs|java|php|sh|ps1|c|cpp|h|hpp)$/i;
const SKIP = /^(\.agents\/(lancedb|tools)\/|.*node_modules\/)/;
const MAX_CHARS = 1000;
const BATCH = 32;

function chunk(content) {
  const chunks = [];
  let text = "";
  let lineStart = 1;
  content.split("\n").forEach((line, i) => {
    if (text && text.length + line.length > MAX_CHARS) {
      if (text.trim()) chunks.push({ text: text.trim(), lineStart });
      text = "";
      lineStart = i + 1;
    }
    text += `${line}\n`;
  });
  if (text.trim()) chunks.push({ text: text.trim(), lineStart });
  return chunks;
}

// Tracked and untracked files, minus anything .gitignore excludes.
const files = execFileSync("git", ["ls-files", "-co", "--exclude-standard"], { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 })
  .split("\n")
  .filter((f) => EXTENSIONS.test(f) && !SKIP.test(f));
console.log(`Found ${files.length} files in ${ROOT}.`);

const rows = [];
for (const filePath of files) {
  let content;
  try {
    content = await fs.readFile(path.join(ROOT, filePath), "utf8");
  } catch {
    continue; // deleted since git listed it, or unreadable
  }
  for (const c of chunk(content)) rows.push({ filePath, lineStart: c.lineStart, text: c.text });
}
if (rows.length === 0) {
  console.error("Nothing to index.");
  process.exit(1);
}

console.log(`Embedding ${rows.length} chunks locally...`);
const embed = await embedder();
for (let i = 0; i < rows.length; i += BATCH) {
  const batch = rows.slice(i, i + BATCH);
  const vectors = await embed(batch.map((r) => r.text));
  batch.forEach((r, j) => {
    r.vector = vectors[j];
  });
  if ((i / BATCH) % 20 === 0) console.log(`  ${Math.min(i + BATCH, rows.length)}/${rows.length}`);
}

const db = await lancedb.connect(DB_PATH);
await db.createTable(TABLE, rows, { mode: "overwrite" });
console.log(`Indexed ${rows.length} chunks from ${files.length} files into ${path.relative(ROOT, DB_PATH)}.`);
