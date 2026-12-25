import { invoke } from "@tauri-apps/api/core";

export interface EmbedAllResult {
  total: number;
  embedded: number;
  skipped: number;
  errors: number;
  lastError: string | null;
}

export interface EmbeddingStatus {
  embeddedNodes: number;
  totalNodes: number;
  coverage: number;
  providerAvailable: boolean;
}

export interface SimilarNode {
  nodeId: string;
  label: string;
  level: string;
  similarity: number;
}

/** Returns false if the node hasn't changed since it was last embedded. */
export async function embedNode(nodeId: string): Promise<boolean> {
  return invoke<boolean>("embed_node", { nodeId });
}

export async function embedAllNodes(): Promise<EmbedAllResult> {
  return invoke<EmbedAllResult>("embed_all_nodes");
}

export async function getEmbeddingStatus(): Promise<EmbeddingStatus> {
  return invoke<EmbeddingStatus>("get_embedding_status");
}

export async function findSimilarNodes(nodeId: string, topK = 5): Promise<SimilarNode[]> {
  return invoke<SimilarNode[]>("find_similar_nodes", { nodeId, topK });
}
