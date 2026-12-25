import { execFileSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { pipeline } from "@huggingface/transformers";

const here = path.dirname(fileURLToPath(import.meta.url));
export const ROOT = execFileSync("git", ["rev-parse", "--show-toplevel"], { cwd: here, encoding: "utf8" }).trim();
export const DB_PATH = path.join(ROOT, ".agents", "lancedb");
export const TABLE = "codebase";

// Runs locally; the model (~25 MB) is downloaded once and cached.
export async function embedder() {
  const extract = await pipeline("feature-extraction", "Xenova/all-MiniLM-L6-v2", { dtype: "fp32" });
  return async (texts) => (await extract(texts, { pooling: "mean", normalize: true })).tolist();
}
