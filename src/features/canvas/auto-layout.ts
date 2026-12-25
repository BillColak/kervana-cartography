import dagre from "@dagrejs/dagre";
import type { Edge, Node } from "@xyflow/react";

const NODE_WIDTH = 200;
const NODE_HEIGHT = 80;

/** Uses each node's real size once it has been drawn, so tall nodes don't overlap the next row. */
export function getLayoutedElements<T extends Node>(
  nodes: T[],
  edges: Edge[],
  direction: "TB" | "LR" = "LR",
): { nodes: T[]; edges: Edge[] } {
  const g = new dagre.graphlib.Graph();
  g.setDefaultEdgeLabel(() => ({}));
  g.setGraph({ rankdir: direction, nodesep: 24, ranksep: 100, marginx: 50, marginy: 50 });

  const width = (n: T) => n.measured?.width ?? NODE_WIDTH;
  const height = (n: T) => n.measured?.height ?? NODE_HEIGHT;
  for (const node of nodes) {
    g.setNode(node.id, { width: width(node), height: height(node) });
  }

  for (const edge of edges) {
    g.setEdge(edge.source, edge.target);
  }

  dagre.layout(g);

  const layoutedNodes = nodes.map((node) => {
    const nodeWithPosition = g.node(node.id);
    return {
      ...node,
      position: {
        x: nodeWithPosition.x - width(node) / 2,
        y: nodeWithPosition.y - height(node) / 2,
      },
    };
  });

  return { nodes: layoutedNodes, edges };
}
