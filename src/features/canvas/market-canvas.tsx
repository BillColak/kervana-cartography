import {
  Background,
  BackgroundVariant,
  type Connection,
  Controls,
  type Edge,
  type Node,
  Panel,
  ReactFlow,
  type ReactFlowInstance,
  type SelectionMode,
  useNodesState,
} from "@xyflow/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import "@xyflow/react/dist/style.css";

import { createEdge } from "@/actions/edges";
import { updateNode } from "@/actions/nodes";
import { useErrorStore } from "@/lib/error-store";
import { useStore } from "@/lib/store";
import { childrenByParent, foldedInto } from "@/lib/tree";
import type { MarketNodeData } from "@/types/market";
import { getLayoutedElements } from "./auto-layout";
import { CanvasContextMenu } from "./canvas-context-menu";
import { nodeTypes } from "./nodes";

/** What a node on the canvas gets on top of the stored data. */
export type CanvasNodeData = MarketNodeData & { childCount: number; foldedCount: number };

interface MarketCanvasProps {
  onFitView: () => void;
  fitViewTrigger: number;
  autoLayoutTrigger?: number;
}

export function MarketCanvas({
  onFitView,
  fitViewTrigger,
  autoLayoutTrigger = 0,
}: MarketCanvasProps) {
  const {
    nodes: storeNodes,
    edges: storeEdges,
    setNodes,
    addEdge,
    selectNode,
    selectedNodeId,
  } = useStore();
  const flow = useRef<ReactFlowInstance<Node<CanvasNodeData>, Edge> | null>(null);
  /** The niche last picked on the canvas itself, which is already in view. */
  const clicked = useRef<string | null>(null);
  const [snapToGrid, setSnapToGrid] = useState(true);
  const pushError = useErrorStore((s) => s.pushError);

  const [nodes, setFlowNodes, onNodesChange] = useNodesState<Node<CanvasNodeData>>([]);
  const folded = useMemo(() => foldedInto(storeNodes), [storeNodes]);

  useEffect(() => {
    const children = childrenByParent(storeNodes);
    const foldedCounts = new Map<string, number>();
    for (const into of folded.values()) foldedCounts.set(into, (foldedCounts.get(into) ?? 0) + 1);

    setFlowNodes((previous) => {
      // Keep the sizes React Flow measured, or every edit makes the nodes blink.
      const measured = new Map(previous.map((n) => [n.id, n.measured]));
      return storeNodes
        .filter((node) => !folded.has(node.id))
        .map((node) => ({
          id: node.id,
          type: "market",
          position: { x: node.x, y: node.y },
          selected: node.id === selectedNodeId,
          measured: measured.get(node.id),
          data: {
            ...node,
            childCount: children.get(node.id)?.length ?? 0,
            foldedCount: foldedCounts.get(node.id) ?? 0,
          },
        }));
    });
  }, [storeNodes, folded, setFlowNodes, selectedNodeId]);

  const edges = useMemo<Edge[]>(
    () =>
      storeEdges
        .filter((edge) => !folded.has(edge.sourceId) && !folded.has(edge.targetId))
        .map((edge) => ({
          id: edge.id,
          source: edge.sourceId,
          target: edge.targetId,
          type: "smoothstep",
          style: { stroke: edge.color, strokeWidth: 2 },
        })),
    [storeEdges, folded],
  );

  /** Move nodes on screen and in the database. Folded branches travel with the node they are in. */
  const move = useCallback(
    (moved: { id: string; x: number; y: number }[]) => {
      const targets = new Map(moved.map((m) => [m.id, m]));
      const current = useStore.getState().nodes;
      const byId = new Map(current.map((n) => [n.id, n]));
      const next = current.map((node) => {
        const into = folded.get(node.id) ?? node.id;
        const to = targets.get(into);
        const from = byId.get(into);
        return to && from
          ? { ...node, x: node.x + to.x - from.x, y: node.y + to.y - from.y }
          : node;
      });
      setNodes(next);
      const changed = next.filter((n, i) => n.x !== current[i].x || n.y !== current[i].y);
      Promise.all(changed.map((n) => updateNode(n.id, { x: n.x, y: n.y }))).catch((err) =>
        pushError(String(err), "Positions not saved"),
      );
    },
    [folded, setNodes, pushError],
  );

  const onConnect = useCallback(
    async ({ source, target }: Connection) => {
      const color = useStore.getState().nodes.find((n) => n.id === source)?.color ?? "#6b7280";
      try {
        addEdge(await createEdge(source, target, color));
      } catch (err) {
        pushError(String(err), "Could not connect");
      }
    },
    [addEdge, pushError],
  );

  useEffect(() => {
    if (fitViewTrigger > 0) flow.current?.fitView({ padding: 0.1, duration: 300 });
  }, [fitViewTrigger]);

  // Show the whole map once the data is in, unless there is a selected niche to go to.
  const hasNodes = nodes.length > 0;
  useEffect(() => {
    if (!hasNodes || useStore.getState().selectedNodeId) return;
    const timer = setTimeout(() => flow.current?.fitView({ padding: 0.1 }), 50);
    return () => clearTimeout(timer);
  }, [hasNodes]);

  // Picked somewhere else (search, sidebar, a wiki link): bring it into view.
  useEffect(() => {
    if (!hasNodes || !selectedNodeId || selectedNodeId === clicked.current) return;
    const { nodes: all } = useStore.getState();
    const target = all.find((n) => n.id === (folded.get(selectedNodeId) ?? selectedNodeId));
    if (!target) return;
    // After the first fit, which runs when the canvas opens.
    const timer = setTimeout(() => {
      const zoom = Math.max(flow.current?.getZoom() ?? 1, 0.8);
      flow.current?.setCenter(target.x + 120, target.y + 50, { zoom, duration: 300 });
    }, 80);
    return () => clearTimeout(timer);
  }, [hasNodes, selectedNodeId, folded]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when the button is pressed, not when nodes change
  useEffect(() => {
    if (autoLayoutTrigger === 0 || nodes.length === 0) return;
    const { nodes: laidOut } = getLayoutedElements(nodes, edges);
    move(laidOut.map((n) => ({ id: n.id, ...n.position })));
    const timer = setTimeout(() => flow.current?.fitView({ padding: 0.1, duration: 300 }), 50);
    return () => clearTimeout(timer);
  }, [autoLayoutTrigger]);

  return (
    <CanvasContextMenu onFitView={onFitView}>
      <div className="w-full h-full bg-gray-50 dark:cosmic-bg">
        <ReactFlow
          nodes={nodes}
          edges={edges}
          onNodesChange={onNodesChange}
          onConnect={onConnect}
          onNodeClick={(_, node) => {
            clicked.current = node.id;
            selectNode(node.id);
          }}
          onNodeDragStop={(_, node, dragged) =>
            move((dragged.length > 0 ? dragged : [node]).map((n) => ({ id: n.id, ...n.position })))
          }
          onPaneClick={() => {
            clicked.current = null;
            selectNode(null);
          }}
          onNodeContextMenu={(_, node) => {
            clicked.current = node.id;
            selectNode(node.id);
          }}
          onPaneContextMenu={() => selectNode(null)}
          onInit={(instance) => {
            flow.current = instance;
          }}
          nodeTypes={nodeTypes}
          connectionLineStyle={{ strokeWidth: 2, stroke: "#94a3b8" }}
          snapToGrid={snapToGrid}
          snapGrid={[20, 20]}
          selectionOnDrag
          selectionMode={"partial" as SelectionMode}
          panOnScroll
          zoomOnDoubleClick={false}
          minZoom={0.05}
          maxZoom={3}
          proOptions={{ hideAttribution: true }}
          deleteKeyCode={null}
        >
          <Background
            gap={20}
            size={1}
            variant={BackgroundVariant.Dots}
            className="dark:opacity-30"
          />
          <Controls
            showInteractive={false}
            className="!bg-card !border-border !shadow-md !rounded-lg overflow-hidden [&>button]:!bg-card [&>button]:!border-border [&>button]:!text-muted-foreground [&>button:hover]:!bg-muted"
          />

          <Panel position="bottom-right" className="!m-3">
            <div className="flex items-center gap-2 text-xs text-muted-foreground bg-card/80 backdrop-blur rounded-lg px-3 py-1.5 border">
              <span>{storeNodes.length} niches</span>
              {folded.size > 0 && <span>· {folded.size} folded away</span>}
              <span>·</span>
              <button
                type="button"
                onClick={() => setSnapToGrid(!snapToGrid)}
                className={snapToGrid ? "text-primary" : ""}
                title={snapToGrid ? "Snap to grid ON" : "Snap to grid OFF"}
              >
                Grid {snapToGrid ? "ON" : "OFF"}
              </button>
            </div>
          </Panel>
        </ReactFlow>
      </div>
    </CanvasContextMenu>
  );
}
