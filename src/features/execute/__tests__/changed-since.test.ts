import { expect, it } from "vitest";
import { changedSince } from "../changed-since";

it("flags an accepted step only when an earlier accepted one changed later", () => {
  const step = (step: number, accepted: boolean, updatedAt: number) =>
    [step, { step, accepted, updatedAt, notes: "", content: "" }] as const;
  const saved = new Map([
    step(1, true, 50),
    step(2, false, 60),
    step(3, true, 40),
    step(4, true, 70),
  ]);
  expect(changedSince(saved, 3)).toEqual([1]);
  expect(changedSince(saved, 4)).toEqual([]);
  expect(changedSince(saved, 2)).toEqual([]);
});
