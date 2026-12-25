import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { confirmDelete } from "@/lib/node-actions";
import { useStore } from "@/lib/store";
import { childrenByParent, descendantIds, pathTo, rootsOf } from "@/lib/tree";
import { cn } from "@/lib/utils";
import type { MarketNodeData } from "@/types/market";
import { ChevronDown, ChevronRight, MoreHorizontal, Search, Trash2 } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";

const statusIndicators: Record<string, string> = {
  "not-started": "bg-gray-400",
  "in-progress": "bg-yellow-400",
  complete: "bg-green-400",
};

const statusLabels: Record<string, string> = {
  "not-started": "Not Started",
  "in-progress": "In Progress",
  complete: "Complete",
};

export function AppSidebar() {
  const { nodes, selectedNodeId, selectNode, setMode, setView, setAddDialogOpen } = useStore();
  const [expandedNodes, setExpandedNodes] = useState<Set<string>>(new Set());
  const [filter, setFilter] = useState("");
  const selectedRow = useRef<HTMLDivElement>(null);

  const rootNodes = useMemo(() => rootsOf(nodes), [nodes]);
  const children = useMemo(() => childrenByParent(nodes), [nodes]);
  const counts = useMemo(
    () => new Map(nodes.map((n) => [n.id, descendantIds(nodes, n.id).size])),
    [nodes],
  );

  // Open the first two levels once the map has loaded.
  const loaded = nodes.length > 0;
  // biome-ignore lint/correctness/useExhaustiveDependencies: only the first time there are nodes
  useEffect(() => {
    const first = rootNodes.flatMap((r) => [r, ...(children.get(r.id) ?? [])]);
    setExpandedNodes(new Set(first.map((n) => n.id)));
  }, [loaded]);

  // Selecting a niche anywhere else opens the way to it here.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when the selection changes
  useEffect(() => {
    const above = pathTo(nodes, selectedNodeId).slice(0, -1);
    if (above.length > 0) setExpandedNodes((prev) => new Set([...prev, ...above.map((n) => n.id)]));
    const timer = setTimeout(() => selectedRow.current?.scrollIntoView({ block: "nearest" }), 0);
    return () => clearTimeout(timer);
  }, [selectedNodeId]);

  const toggleExpanded = (nodeId: string) => {
    setExpandedNodes((prev) => {
      const next = new Set(prev);
      if (next.has(nodeId)) {
        next.delete(nodeId);
      } else {
        next.add(nodeId);
      }
      return next;
    });
  };

  const expandAll = () => setExpandedNodes(new Set(nodes.map((n) => n.id)));
  const collapseAll = () => setExpandedNodes(new Set());

  // Filter nodes by label
  const matchesFilter = useMemo(() => {
    if (!filter.trim()) return new Set(nodes.map((n) => n.id));
    const term = filter.toLowerCase();
    const matching = new Set<string>();

    for (const node of nodes) {
      if (
        node.label.toLowerCase().includes(term) ||
        node.tags.some((t) => t.toLowerCase().includes(term))
      ) {
        for (const n of pathTo(nodes, node.id)) matching.add(n.id);
      }
    }
    return matching;
  }, [filter, nodes]);

  const handleEditNode = (nodeId: string) => {
    selectNode(nodeId);
    setMode("explore");
    setView("split");
  };

  const handleAddChild = (nodeId: string) => {
    selectNode(nodeId);
    setAddDialogOpen(true);
  };

  // Stats
  const totalNodes = nodes.length;
  const completedNodes = nodes.filter((n) => n.researchStatus === "complete").length;

  const renderNode = (node: MarketNodeData, depth = 0) => {
    if (!matchesFilter.has(node.id)) return null;

    const visibleChildren = (children.get(node.id) ?? []).filter((c) => matchesFilter.has(c.id));
    const isSelected = node.id === selectedNodeId;
    const isExpanded = expandedNodes.has(node.id) || filter.trim() !== "";
    const hasChildren = visibleChildren.length > 0;
    const descendantCount = counts.get(node.id) ?? 0;

    return (
      <div key={node.id}>
        <div
          ref={isSelected ? selectedRow : undefined}
          className={cn(
            "w-full text-left px-2 py-1.5 text-sm rounded flex items-center gap-1.5 group cursor-pointer transition-colors",
            isSelected
              ? "bg-blue-50 dark:bg-blue-900/30 text-blue-700 dark:text-blue-300 font-medium"
              : "hover:bg-gray-100 dark:hover:bg-gray-700/50",
          )}
          style={{ paddingLeft: `${depth * 16 + 8}px` }}
        >
          {/* Expand/collapse toggle */}
          <button
            type="button"
            aria-label={isExpanded ? `Close ${node.label}` : `Open ${node.label}`}
            className="flex-shrink-0 hover:bg-gray-200 dark:hover:bg-gray-600 rounded p-0.5"
            onClick={(e) => {
              e.stopPropagation();
              if (hasChildren) toggleExpanded(node.id);
            }}
          >
            {hasChildren ? (
              isExpanded ? (
                <ChevronDown className="w-3.5 h-3.5" />
              ) : (
                <ChevronRight className="w-3.5 h-3.5" />
              )
            ) : (
              <div className="w-3.5 h-3.5" />
            )}
          </button>

          {/* Color dot */}
          <div
            className="w-2.5 h-2.5 rounded-full flex-shrink-0"
            style={{ backgroundColor: node.color }}
          />

          {/* Research status */}
          <div
            className={cn(
              "w-1.5 h-1.5 rounded-full flex-shrink-0",
              statusIndicators[node.researchStatus],
            )}
            role="img"
            aria-label={statusLabels[node.researchStatus]}
            title={statusLabels[node.researchStatus]}
          />

          {/* Label — clickable */}
          <button
            type="button"
            title={node.label}
            className="truncate flex-1 text-left bg-transparent border-none p-0 cursor-pointer"
            onClick={() => selectNode(node.id)}
            onDoubleClick={() => handleEditNode(node.id)}
          >
            {node.label}
          </button>

          {/* Descendant count */}
          {descendantCount > 0 && (
            <span className="text-xs text-gray-400 dark:text-gray-500 flex-shrink-0">
              {descendantCount}
            </span>
          )}

          {/* Validation score */}
          {node.validationScore != null && node.validationScore > 0 && (
            <span
              className={cn(
                "text-xs font-mono flex-shrink-0 px-1 rounded",
                node.validationScore >= 70
                  ? "text-green-600 bg-green-50 dark:bg-green-900/30"
                  : node.validationScore >= 40
                    ? "text-yellow-600 bg-yellow-50 dark:bg-yellow-900/30"
                    : "text-red-600 bg-red-50 dark:bg-red-900/30",
              )}
            >
              {Math.round(node.validationScore)}
            </span>
          )}

          {/* Actions */}
          <div className="flex-shrink-0 opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 transition-opacity flex items-center">
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button
                  size="sm"
                  variant="ghost"
                  className="h-5 w-5 p-0"
                  aria-label={`More for ${node.label}`}
                  onClick={(e) => e.stopPropagation()}
                >
                  <MoreHorizontal className="w-3 h-3" />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem onClick={() => handleEditNode(node.id)}>Edit</DropdownMenuItem>
                <DropdownMenuItem onClick={() => handleAddChild(node.id)}>
                  Add a niche under it
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem
                  className="text-red-600 dark:text-red-400"
                  onClick={() => confirmDelete(node.id)}
                >
                  <Trash2 className="w-3 h-3 mr-2" />
                  Delete
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </div>

        {/* Children */}
        {isExpanded && visibleChildren.map((child) => renderNode(child, depth + 1))}
      </div>
    );
  };

  return (
    <div className="w-64 h-full bg-white dark:cosmic-panel border-r border-gray-200 dark:border-border flex flex-col">
      {/* Header */}
      <div className="p-3 border-b border-gray-200 dark:border-gray-700">
        <div className="flex items-center justify-between mb-2">
          <h2 className="flex items-center gap-2 text-sm font-semibold">
            <img src="/icon.svg" alt="" className="h-6 w-6" />
            Kervana
          </h2>
          <div className="flex gap-1">
            <Button
              size="sm"
              variant="ghost"
              className="h-6 px-2 text-xs"
              onClick={expandAll}
              title="Expand all"
              aria-label="Expand all"
            >
              +
            </Button>
            <Button
              size="sm"
              variant="ghost"
              className="h-6 px-2 text-xs"
              onClick={collapseAll}
              title="Collapse all"
              aria-label="Collapse all"
            >
              −
            </Button>
          </div>
        </div>

        {/* Filter */}
        <div className="relative">
          <Search className="absolute left-2 top-1/2 -translate-y-1/2 w-3 h-3 text-gray-400" />
          <Input
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            placeholder="Filter..."
            className="h-7 text-xs pl-7"
          />
        </div>

        {/* Stats */}
        <div className="flex items-center gap-3 mt-2 text-xs text-gray-500 dark:text-gray-400">
          <span>{totalNodes} niches</span>
          <span>
            {completedNodes}/{totalNodes} researched
          </span>
        </div>
      </div>

      {/* Tree */}
      <div className="flex-1 overflow-y-auto p-1">{rootNodes.map((node) => renderNode(node))}</div>
    </div>
  );
}
