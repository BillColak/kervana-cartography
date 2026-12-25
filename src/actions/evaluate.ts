import { invokeCommand } from "@/lib/tauri";

export type FrameworkId =
  | "swot"
  | "vrio"
  | "porters-5"
  | "tam-sam-som"
  | "barriers"
  | "jtbd"
  | "blue-ocean"
  | "bcg"
  | "lean-canvas";

export interface FrameworkResult {
  framework: FrameworkId;
  score: number;
  // biome-ignore lint/suspicious/noExplicitAny: each framework has its own shape, checked by the backend
  data: any;
  /** Model that wrote it, or "edited" once the user changed something. */
  model: string;
  updatedAt: number;
}

export interface Evaluation {
  results: FrameworkResult[];
  fitScore: number | null;
  /** How many frameworks the score rests on. */
  fitBasis: number;
  acceptedSteps: number;
}

export interface FounderProfile {
  technicalSkills: string[];
  domainExpertise: string[];
  unfairAdvantages: string[];
  availableCapital: string;
  timeCommitment: string;
  teamSize: number;
  riskTolerance: string;
}

export interface StepResult {
  step: number;
  notes: string;
  content: string;
  accepted: boolean;
  updatedAt: number;
}

export const getEvaluation = (nodeId: string) =>
  invokeCommand<Evaluation>("get_evaluation", { nodeId });

export const runFramework = (nodeId: string, framework: FrameworkId) =>
  invokeCommand<Evaluation>("run_framework", { nodeId, framework });

export const saveFramework = (nodeId: string, framework: FrameworkId, data: unknown) =>
  invokeCommand<Evaluation>("save_framework", { nodeId, framework, data });

export const getFounderProfile = () => invokeCommand<FounderProfile | null>("get_founder_profile");

export const saveFounderProfile = (profile: FounderProfile) =>
  invokeCommand<void>("save_founder_profile", { profile });

export const getSteps = (nodeId: string) => invokeCommand<StepResult[]>("get_steps", { nodeId });

export const saveStep = (nodeId: string, step: Omit<StepResult, "updatedAt">) =>
  invokeCommand<Evaluation>("save_step", { nodeId, ...step });

/** Returns a draft. Nothing is saved until the user takes it. */
export const draftStep = (nodeId: string, step: number, notes: string) =>
  invokeCommand<string>("draft_step", { nodeId, step, notes });
