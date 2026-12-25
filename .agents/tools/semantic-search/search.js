import * as lancedb from "@lancedb/lancedb";
import { DB_PATH, TABLE, embedder } from "./shared.js";

const query = process.argv.slice(2).join(" ").trim();
if (!query) {
  console.error('Usage: node .agents/tools/semantic-search/search.js "what you are looking for"');
  process.exit(1);
}

let table;
try {
  table = await (await lancedb.connect(DB_PATH)).openTable(TABLE);
} catch {
  console.error("No index yet. Run: cd .agents/tools/semantic-search && npm install && npm run index");
  process.exit(1);
}

const [vector] = await (await embedder())([query]);
const results = await table.vectorSearch(vector).distanceType("cosine").limit(10).toArray();

console.log(`\n=== RESULTS FOR: "${query}" ===\n`);
if (results.length === 0) console.log("No results.");
results.forEach((r, i) => {
  console.log(`[${i + 1}] ${r.filePath}:${r.lineStart}  (similarity ${(1 - r._distance).toFixed(3)})`);
  console.log(r.text);
  console.log("---\n");
});
