import { type SimilarNode, embedNode, findSimilarNodes } from "@/actions/embeddings";
import type { ResearchType } from "@/actions/research";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useErrorStore } from "@/lib/error-store";
import { addNode, confirmDelete, saveNode } from "@/lib/node-actions";
import { useResearchStore } from "@/lib/research-store";
import { useStore } from "@/lib/store";
import { childrenByParent } from "@/lib/tree";
import type { ResearchStatus } from "@/types/market";
import { useState } from "react";

const COLORS = [
  ["Blue", "#3b82f6"],
  ["Cyan", "#06B6D4"],
  ["Green", "#10b981"],
  ["Yellow", "#eab308"],
  ["Purple", "#A855F7"],
  ["Red", "#EF4444"],
  ["Gray", "#6B7280"],
];

const STATUSES: [string, ResearchStatus, string][] = [
  ["Not Started", "not-started", "bg-gray-400"],
  ["In Progress", "in-progress", "bg-yellow-400"],
  ["Complete", "complete", "bg-green-400"],
];

/** Right-click menu for the canvas. Right-clicking a node selects it first, so this acts on the selection. */
export function CanvasContextMenu({
  children,
  onFitView,
}: { children: React.ReactNode; onFitView: () => void }) {
  const { nodes, selectedNodeId, selectNode, setView, setMode, setShowResearch, setAddDialogOpen } =
    useStore();
  const node = nodes.find((n) => n.id === selectedNodeId);
  const { run, running } = useResearchStore();
  const pushError = useErrorStore((s) => s.pushError);
  const [similar, setSimilar] = useState<{ label: string; items: SimilarNode[] } | null>(null);

  const research = (type: ResearchType) => {
    if (!node) return;
    setShowResearch(true);
    run(node.id, type);
  };

  const duplicate = async () => {
    if (!node) return;
    const copy = await addNode(
      {
        label: `${node.label} (copy)`,
        level: node.level,
        color: node.color,
        parentId: node.parentId,
        x: node.x + 250,
        y: node.y,
      },
      {
        markdown: node.markdown,
        tags: node.tags,
        painPoints: node.painPoints,
        audiences: node.audiences,
        competition: node.competition ?? undefined,
      },
    );
    if (copy) selectNode(copy.id);
  };

  const findSimilar = async () => {
    if (!node) return;
    try {
      await embedNode(node.id);
      setSimilar({ label: node.label, items: await findSimilarNodes(node.id) });
    } catch (err) {
      pushError(String(err), "find similar niches");
    }
  };

  const hasChildren = node && childrenByParent(nodes).has(node.id);
  const busy = node ? node.id in running : false;

  return (
    <>
      <ContextMenu>
        <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
        <ContextMenuContent className="w-52">
          {node ? (
            <>
              <ContextMenuItem onClick={() => setView("split")}>Edit</ContextMenuItem>
              <ContextMenuItem onClick={() => setAddDialogOpen(true)}>Add Child</ContextMenuItem>
              <ContextMenuItem onClick={duplicate}>Duplicate</ContextMenuItem>
              {hasChildren && (
                <ContextMenuItem onClick={() => saveNode(node.id, { collapsed: !node.collapsed })}>
                  {node.collapsed ? "Unfold branch" : "Fold branch"}
                </ContextMenuItem>
              )}
              <ContextMenuSeparator />
              <ContextMenuItem onClick={() => research("EXPAND")} disabled={busy}>
                Suggest sub-niches
              </ContextMenuItem>
              <ContextMenuItem onClick={() => research("PAIN_POINTS")} disabled={busy}>
                Find pain points
              </ContextMenuItem>
              <ContextMenuItem onClick={() => research("VALIDATE")} disabled={busy}>
                Validate niche
              </ContextMenuItem>
              <ContextMenuItem onClick={findSimilar}>Find similar niches</ContextMenuItem>
              <ContextMenuSeparator />
              <ContextMenuItem onClick={() => setMode("evaluate")}>Evaluate fit</ContextMenuItem>
              <ContextMenuItem onClick={() => setMode("execute")}>
                Plan the 24 steps
              </ContextMenuItem>
              <ContextMenuSeparator />
              <ContextMenuSub>
                <ContextMenuSubTrigger>Change Color</ContextMenuSubTrigger>
                <ContextMenuSubContent>
                  {COLORS.map(([name, color]) => (
                    <ContextMenuItem key={color} onClick={() => saveNode(node.id, { color })}>
                      <div className="w-4 h-4 mr-2 rounded" style={{ backgroundColor: color }} />
                      {name}
                    </ContextMenuItem>
                  ))}
                </ContextMenuSubContent>
              </ContextMenuSub>
              <ContextMenuSub>
                <ContextMenuSubTrigger>Set Research Status</ContextMenuSubTrigger>
                <ContextMenuSubContent>
                  {STATUSES.map(([name, researchStatus, dot]) => (
                    <ContextMenuItem
                      key={researchStatus}
                      onClick={() => saveNode(node.id, { researchStatus })}
                    >
                      <div className={`w-3 h-3 mr-2 rounded-full ${dot}`} />
                      {name}
                    </ContextMenuItem>
                  ))}
                </ContextMenuSubContent>
              </ContextMenuSub>
              <ContextMenuSeparator />
              <ContextMenuItem
                onClick={() => confirmDelete(node.id)}
                className="text-red-600 dark:text-red-400"
              >
                Delete
              </ContextMenuItem>
            </>
          ) : (
            <>
              <ContextMenuItem onClick={() => setAddDialogOpen(true)}>
                Add Root Node
              </ContextMenuItem>
              <ContextMenuItem onClick={onFitView}>Fit View</ContextMenuItem>
            </>
          )}
        </ContextMenuContent>
      </ContextMenu>

      <Dialog open={similar !== null} onOpenChange={() => setSimilar(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Similar to {similar?.label}</DialogTitle>
            <DialogDescription>
              {similar?.items.length
                ? "Compared by meaning, using name, notes and pain points."
                : "Nothing to compare with yet. Press Index niches in the toolbar first."}
            </DialogDescription>
          </DialogHeader>
          <ul className="space-y-1">
            {similar?.items.map((s) => (
              <li key={s.nodeId}>
                <button
                  type="button"
                  className="flex w-full justify-between rounded-md px-3 py-2 text-sm hover:bg-muted"
                  onClick={() => {
                    selectNode(s.nodeId);
                    setSimilar(null);
                  }}
                >
                  <span>{s.label}</span>
                  <span className="text-muted-foreground">{Math.round(s.similarity * 100)}%</span>
                </button>
              </li>
            ))}
          </ul>
        </DialogContent>
      </Dialog>
    </>
  );
}
