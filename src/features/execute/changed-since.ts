import type { StepResult } from "@/actions/evaluate";

/** Accepted earlier steps that changed after this one was last saved. */
export function changedSince(saved: Map<number, StepResult>, step: number): number[] {
  const own = saved.get(step);
  if (!own?.accepted) return [];
  return [...saved.values()]
    .filter((s) => s.step < step && s.accepted && s.updatedAt > own.updatedAt)
    .map((s) => s.step);
}
