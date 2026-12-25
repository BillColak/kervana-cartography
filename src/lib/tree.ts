import type { MarketNodeData, NodeLevel } from "@/types/market";

export const LEVELS: NodeLevel[] = ["root", "core-market", "submarket", "niche", "sub-niche"];

export function childLevel(parent: NodeLevel): NodeLevel {
  return LEVELS[Math.min(LEVELS.indexOf(parent) + 1, LEVELS.length - 1)];
}

type TreeNode = Pick<MarketNodeData, "id" | "parentId">;

export function childrenByParent<T extends TreeNode>(nodes: T[]): Map<string, T[]> {
  const map = new Map<string, T[]>();
  for (const node of nodes) {
    if (!node.parentId) continue;
    const siblings = map.get(node.parentId);
    if (siblings) siblings.push(node);
    else map.set(node.parentId, [node]);
  }
  return map;
}

/** Ids of everything under a node, not including the node itself. */
export function descendantIds(nodes: TreeNode[], id: string): Set<string> {
  const children = childrenByParent(nodes);
  const found = new Set<string>();
  const queue = [id];
  for (let next = queue.pop(); next !== undefined; next = queue.pop()) {
    for (const child of children.get(next) ?? []) {
      if (child.id !== id && !found.has(child.id)) {
        found.add(child.id);
        queue.push(child.id);
      }
    }
  }
  return found;
}

/** From the top of the tree down to and including the node. */
export function pathTo<T extends TreeNode>(nodes: T[], id: string | null): T[] {
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const path: T[] = [];
  let current = id ? byId.get(id) : undefined;
  while (current && !path.includes(current)) {
    path.unshift(current);
    current = current.parentId ? byId.get(current.parentId) : undefined;
  }
  return path;
}

/** Nodes with no parent, or whose parent is gone. */
export function rootsOf<T extends TreeNode>(nodes: T[]): T[] {
  const ids = new Set(nodes.map((n) => n.id));
  return nodes.filter((n) => !n.parentId || !ids.has(n.parentId));
}

/** For every node inside a collapsed branch, the collapsed node it is folded into. */
export function foldedInto(nodes: MarketNodeData[]): Map<string, string> {
  const folded = new Map<string, string>();
  const children = childrenByParent(nodes);
  const visit = (node: MarketNodeData, into: string | null, seen: Set<string>) => {
    if (seen.has(node.id)) return;
    seen.add(node.id);
    if (into) folded.set(node.id, into);
    const next = into ?? (node.collapsed ? node.id : null);
    for (const child of children.get(node.id) ?? []) visit(child, next, seen);
  };
  const seen = new Set<string>();
  for (const root of rootsOf(nodes)) visit(root, null, seen);
  return folded;
}
