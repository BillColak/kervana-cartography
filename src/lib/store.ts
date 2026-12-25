import { descendantIds } from "@/lib/tree";
import type { MarketEdgeData, MarketNodeData } from "@/types/market";
import { create } from "zustand";

/** Explore finds niches, Evaluate judges one, Execute plans the business. */
export type Mode = "explore" | "evaluate" | "execute";
export type ViewMode = "canvas" | "split";

interface StoreState {
  nodes: MarketNodeData[];
  edges: MarketEdgeData[];
  selectedNodeId: string | null;
  mode: Mode;
  view: ViewMode;
  sidebarOpen: boolean;
  showResearch: boolean;
  addDialogOpen: boolean;

  // Node actions
  setNodes: (nodes: MarketNodeData[]) => void;
  addNode: (node: MarketNodeData) => void;
  updateNode: (id: string, updates: Partial<MarketNodeData>) => void;
  removeNode: (id: string) => void;

  // Edge actions
  setEdges: (edges: MarketEdgeData[]) => void;
  addEdge: (edge: MarketEdgeData) => void;

  // UI actions
  selectNode: (id: string | null) => void;
  setMode: (mode: Mode) => void;
  setView: (view: ViewMode) => void;
  toggleSidebar: () => void;
  setShowResearch: (show: boolean) => void;
  setAddDialogOpen: (open: boolean) => void;
}

export const useStore = create<StoreState>((set) => ({
  nodes: [],
  edges: [],
  selectedNodeId: null,
  mode: "explore",
  view: "canvas",
  sidebarOpen: true,
  showResearch: false,
  addDialogOpen: false,

  setNodes: (nodes) => set({ nodes }),
  addNode: (node) => set((state) => ({ nodes: [...state.nodes, node] })),
  updateNode: (id, updates) =>
    set((state) => ({
      nodes: state.nodes.map((node) => (node.id === id ? { ...node, ...updates } : node)),
    })),
  /** Takes everything under the node with it, like the database does. */
  removeNode: (id) =>
    set((state) => {
      const gone = descendantIds(state.nodes, id).add(id);
      return {
        nodes: state.nodes.filter((node) => !gone.has(node.id)),
        edges: state.edges.filter((edge) => !gone.has(edge.sourceId) && !gone.has(edge.targetId)),
        selectedNodeId:
          state.selectedNodeId && gone.has(state.selectedNodeId) ? null : state.selectedNodeId,
      };
    }),

  setEdges: (edges) => set({ edges }),
  /** A node has one parent, so a new edge replaces the one that was there. */
  addEdge: (edge) =>
    set((state) => ({
      edges: [...state.edges.filter((e) => e.targetId !== edge.targetId), edge],
      nodes: state.nodes.map((n) =>
        n.id === edge.targetId ? { ...n, parentId: edge.sourceId } : n,
      ),
    })),

  selectNode: (id) => set({ selectedNodeId: id }),
  setMode: (mode) => set({ mode }),
  setView: (view) => set({ view }),
  toggleSidebar: () => set((state) => ({ sidebarOpen: !state.sidebarOpen })),
  setShowResearch: (showResearch) => set({ showResearch }),
  setAddDialogOpen: (addDialogOpen) => set({ addDialogOpen }),
}));
