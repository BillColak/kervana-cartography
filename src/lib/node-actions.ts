import { createEdge } from "@/actions/edges";
import { createNode, deleteNode, updateNode } from "@/actions/nodes";
import type { SubNicheSuggestion } from "@/actions/research";
import { useErrorStore } from "@/lib/error-store";
import { useStore } from "@/lib/store";
import { childLevel, descendantIds } from "@/lib/tree";
import type {
  CompetitionLevel,
  CreateNodeInput,
  MarketNodeData,
  UpdateNodeInput,
} from "@/types/market";

/** Things the user does to nodes from more than one place. Each saves first, then updates the screen. */

const fail = (err: unknown, what: string) => useErrorStore.getState().pushError(String(err), what);

/**
 * Show a change at once and save it. Only the changed fields, so two quick edits can't undo each
 * other. Returns whether it was saved.
 */
export async function saveNode(id: string, updates: UpdateNodeInput): Promise<boolean> {
  useStore.getState().updateNode(id, { ...updates });
  try {
    await updateNode(id, { ...updates });
    return true;
  } catch (err) {
    fail(err, "Not saved");
    return false;
  }
}

export async function addNode(
  input: CreateNodeInput,
  details?: UpdateNodeInput,
): Promise<MarketNodeData | null> {
  try {
    let node = await createNode(input);
    if (details) node = await updateNode(node.id, details);
    const edge = input.parentId ? await createEdge(input.parentId, node.id, input.color) : null;
    const store = useStore.getState();
    store.addNode(node);
    if (edge) store.addEdge(edge);
    return node;
  } catch (err) {
    fail(err, "Could not add the niche");
    return null;
  }
}

/** A free spot in the column to the right of a parent. */
export function spotUnder(parent: MarketNodeData): { x: number; y: number } {
  const children = useStore.getState().nodes.filter((n) => n.parentId === parent.id);
  if (children.length === 0) return { x: parent.x + 340, y: parent.y };
  return {
    x: Math.max(...children.map((c) => c.x)),
    y: Math.max(...children.map((c) => c.y)) + 160,
  };
}

export function addSuggestion(
  parent: MarketNodeData,
  s: SubNicheSuggestion,
): Promise<MarketNodeData | null> {
  const competition = s.competition_level.toLowerCase();
  return addNode(
    {
      label: s.label,
      level: childLevel(parent.level),
      color: parent.color,
      parentId: parent.id,
      ...spotUnder(parent),
    },
    {
      markdown: s.description,
      tags: s.keywords,
      painPoints: s.pain_points,
      audiences: s.audiences,
      competition: ["low", "medium", "high"].includes(competition)
        ? (competition as CompetitionLevel)
        : undefined,
    },
  );
}

export async function confirmDelete(id: string): Promise<void> {
  const { nodes, removeNode } = useStore.getState();
  const node = nodes.find((n) => n.id === id);
  if (!node) return;
  const below = descendantIds(nodes, id).size;
  const what = below > 0 ? `"${node.label}" and the ${below} under it` : `"${node.label}"`;
  if (!window.confirm(`Delete ${what}? Notes and results go too. This can't be undone.`)) return;
  try {
    await deleteNode(id);
    removeNode(id);
  } catch (err) {
    fail(err, "Could not delete");
  }
}
