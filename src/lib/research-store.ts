import { getNode } from "@/actions/nodes";
import {
  type ResearchJob,
  type ResearchType,
  getResearchResults,
  startResearch,
} from "@/actions/research";
import { useErrorStore } from "@/lib/error-store";
import { useStore } from "@/lib/store";
import { parseJsonResponse } from "@/lib/utils";
import { create } from "zustand";

interface ResearchState {
  /** Node id to the research running on it. One at a time per node. */
  running: Record<string, ResearchType>;
  results: Record<string, ResearchJob[]>;

  run: (nodeId: string, jobType: ResearchType) => Promise<void>;
  loadResults: (nodeId: string) => Promise<void>;
}

export const useResearchStore = create<ResearchState>((set, get) => ({
  running: {},
  results: {},

  run: async (nodeId, jobType) => {
    if (get().running[nodeId]) return;
    set((s) => ({ running: { ...s.running, [nodeId]: jobType } }));
    try {
      const job = await startResearch(nodeId, jobType);
      set((s) => ({ results: { ...s.results, [nodeId]: [job, ...(s.results[nodeId] ?? [])] } }));
      // The backend copied the findings onto the node; show them.
      useStore.getState().updateNode(nodeId, await getNode(nodeId));
    } catch (err) {
      useErrorStore.getState().pushError(String(err), "AI research");
    } finally {
      set((s) => {
        const { [nodeId]: _, ...running } = s.running;
        return { running };
      });
    }
  },

  loadResults: async (nodeId) => {
    try {
      const jobs = await getResearchResults(nodeId);
      set((s) => ({ results: { ...s.results, [nodeId]: jobs } }));
    } catch (err) {
      useErrorStore.getState().pushError(String(err), "load research");
    }
  },
}));

/** Newest finding of one kind for a node. */
export function latestResult<T>(jobs: ResearchJob[] | undefined, jobType: ResearchType): T | null {
  const json = jobs?.find((j) => j.jobType === jobType)?.resultJson;
  if (!json) return null;
  try {
    return parseJsonResponse<T>(json);
  } catch {
    return null; // saved by an old version, before answers were checked
  }
}
