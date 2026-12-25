import {
  type Evaluation,
  type FounderProfile,
  type FrameworkId,
  getEvaluation,
  getFounderProfile,
  runFramework,
  saveFramework,
} from "@/actions/evaluate";
import { useErrorStore } from "@/lib/error-store";
import { useStore } from "@/lib/store";
import { create } from "zustand";

interface EvaluateState {
  evaluations: Record<string, Evaluation>;
  /** "nodeId/framework" for each analysis in progress. Lives here so it survives switching pages. */
  running: string[];
  /** undefined until loaded, null when never filled in. */
  founder: FounderProfile | null | undefined;

  load: (nodeId: string) => Promise<void>;
  loadFounder: () => Promise<void>;
  setFounder: (founder: FounderProfile) => void;
  setEvaluation: (nodeId: string, evaluation: Evaluation) => void;
  run: (nodeId: string, framework: FrameworkId) => Promise<boolean>;
  /** Returns whether it was saved. */
  edit: (nodeId: string, framework: FrameworkId, data: unknown) => Promise<boolean>;
}

const fail = (err: unknown, what: string) => useErrorStore.getState().pushError(String(err), what);

export const useEvaluateStore = create<EvaluateState>((set, get) => ({
  evaluations: {},
  running: [],
  founder: undefined,

  load: async (nodeId) => {
    try {
      get().setEvaluation(nodeId, await getEvaluation(nodeId));
    } catch (err) {
      fail(err, "load evaluation");
    }
  },
  loadFounder: async () => {
    try {
      set({ founder: await getFounderProfile() });
    } catch (err) {
      fail(err, "load founder profile");
    }
  },
  setFounder: (founder) => set({ founder }),
  setEvaluation: (nodeId, evaluation) => {
    set((s) => ({ evaluations: { ...s.evaluations, [nodeId]: evaluation } }));
    useStore.getState().updateNode(nodeId, {
      fitScore: evaluation.fitScore,
      fitBasis: evaluation.fitBasis,
    });
  },
  run: async (nodeId, framework) => {
    const key = `${nodeId}/${framework}`;
    if (get().running.includes(key)) return false;
    set((s) => ({ running: [...s.running, key] }));
    try {
      get().setEvaluation(nodeId, await runFramework(nodeId, framework));
      return true;
    } catch (err) {
      fail(err, "analysis");
      return false;
    } finally {
      set((s) => ({ running: s.running.filter((k) => k !== key) }));
    }
  },
  edit: async (nodeId, framework, data) => {
    try {
      get().setEvaluation(nodeId, await saveFramework(nodeId, framework, data));
      return true;
    } catch (err) {
      fail(err, "Not saved");
      return false;
    }
  },
}));
