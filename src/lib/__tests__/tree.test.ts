import type { MarketNodeData } from "@/types/market";
import { describe, expect, it } from "vitest";
import { childLevel, descendantIds, foldedInto, pathTo, rootsOf } from "../tree";

const node = (id: string, parentId: string | null, collapsed = false) =>
  ({ id, parentId, collapsed }) as MarketNodeData;
const tree = [
  node("a", null),
  node("b", "a", true),
  node("c", "b", true),
  node("d", "c"),
  node("e", "gone"),
];

describe("tree", () => {
  it("finds descendants, paths and roots", () => {
    expect([...descendantIds(tree, "b")].sort()).toEqual(["c", "d"]);
    expect(pathTo(tree, "d").map((n) => n.id)).toEqual(["a", "b", "c", "d"]);
    expect(rootsOf(tree).map((n) => n.id)).toEqual(["a", "e"]);
  });

  it("folds into the outermost collapsed node", () => {
    expect(Object.fromEntries(foldedInto(tree))).toEqual({ c: "b", d: "b" });
  });

  it("survives a loop", () => {
    const loop = [node("x", "y"), node("y", "x")];
    expect([...descendantIds(loop, "x")]).toEqual(["y"]);
    expect(pathTo(loop, "x")).toHaveLength(2);
  });

  it("stops at the deepest level", () => {
    expect(childLevel("niche")).toBe("sub-niche");
    expect(childLevel("sub-niche")).toBe("sub-niche");
  });
});
