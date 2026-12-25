import { embedAllNodes } from "@/actions/embeddings";
import { searchNodes } from "@/actions/nodes";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { downloadFile, exportTreeAsMarkdown } from "@/features/export/export-markdown";
import { useErrorStore } from "@/lib/error-store";
import { type Mode, useStore } from "@/lib/store";
import { cn } from "@/lib/utils";
import type { MarketNodeData } from "@/types/market";
import {
  BarChart3,
  Brain,
  Columns,
  Database,
  Download,
  FolderInput,
  LayoutGrid,
  Loader2,
  Maximize2,
  Moon,
  PanelLeft,
  PanelLeftClose,
  Plus,
  Search,
  Sun,
} from "lucide-react";
import { useRef, useState } from "react";

const MODES: { id: Mode; label: string; hint: string }[] = [
  { id: "explore", label: "Explore", hint: "Map markets and find niches" },
  { id: "evaluate", label: "Evaluate", hint: "Check whether a niche suits you" },
  { id: "execute", label: "Execute", hint: "Plan the business in 24 steps" },
];

interface AppToolbarProps {
  onFitView: () => void;
  onAutoLayout: () => void;
  onToggleStats: () => void;
  showStats: boolean;
  onImport: () => void;
  onExportObsidian: () => void;
  isDark: boolean;
  onToggleDarkMode: () => void;
}

export function AppToolbar({
  onFitView,
  onAutoLayout,
  onToggleStats,
  showStats,
  onImport,
  onExportObsidian,
  isDark,
  onToggleDarkMode,
}: AppToolbarProps) {
  const {
    nodes,
    mode,
    setMode,
    view,
    setView,
    sidebarOpen,
    toggleSidebar,
    showResearch,
    setShowResearch,
    setAddDialogOpen,
  } = useStore();
  const [embedding, setEmbedding] = useState(false);
  const pushError = useErrorStore((s) => s.pushError);

  const embedAll = async () => {
    setEmbedding(true);
    try {
      const { errors, lastError } = await embedAllNodes();
      if (lastError) pushError(`${errors} not indexed. ${lastError}`, "index niches");
    } catch (e) {
      pushError(String(e), "index niches");
    }
    setEmbedding(false);
  };

  return (
    <div className="bg-background border-b px-3 py-2 flex flex-wrap items-center gap-2">
      <IconButton label={`${sidebarOpen ? "Hide" : "Show"} sidebar`} onClick={toggleSidebar}>
        {sidebarOpen ? <PanelLeftClose /> : <PanelLeft />}
      </IconButton>

      <nav aria-label="Mode" className="flex rounded-lg bg-muted p-1">
        {MODES.map((m) => (
          <button
            key={m.id}
            type="button"
            title={m.hint}
            aria-current={mode === m.id ? "page" : undefined}
            onClick={() => setMode(m.id)}
            className={cn(
              "rounded-md px-3 py-1 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground",
              mode === m.id && "bg-background text-foreground shadow",
            )}
          >
            {m.label}
          </button>
        ))}
      </nav>

      {mode === "explore" && (
        <>
          <Button size="sm" onClick={() => setAddDialogOpen(true)} className="gap-1.5 ml-1">
            <Plus className="w-4 h-4" />
            Add niche
          </Button>
          <IconButton label="Fit view" onClick={onFitView}>
            <Maximize2 />
          </IconButton>
          <IconButton label="Auto layout" onClick={onAutoLayout}>
            <LayoutGrid />
          </IconButton>
        </>
      )}

      <SearchBox />

      {mode === "explore" && (
        <>
          <Button
            size="sm"
            variant={view === "split" ? "secondary" : "ghost"}
            aria-pressed={view === "split"}
            onClick={() => setView(view === "split" ? "canvas" : "split")}
            className="gap-1.5"
          >
            <Columns className="w-4 h-4" />
            Note
          </Button>
          <Button
            size="sm"
            variant={showResearch ? "secondary" : "ghost"}
            aria-pressed={showResearch}
            onClick={() => setShowResearch(!showResearch)}
            className="gap-1.5"
          >
            <Brain className="w-4 h-4" />
            Research
          </Button>
          <Button
            size="sm"
            variant={showStats ? "secondary" : "ghost"}
            aria-pressed={showStats}
            onClick={onToggleStats}
            className="gap-1.5"
          >
            <BarChart3 className="w-4 h-4" />
            Stats
          </Button>
        </>
      )}

      <IconButton
        label={embedding ? "Indexing..." : "Index niches, so the AI can use related ones"}
        onClick={embedAll}
        disabled={embedding}
      >
        {embedding ? <Loader2 className="animate-spin" /> : <Database />}
      </IconButton>
      <IconButton label="Import from Obsidian" onClick={onImport}>
        <FolderInput />
      </IconButton>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            size="sm"
            variant="ghost"
            className="h-8 w-8 p-0"
            aria-label="Export"
            title="Export"
          >
            <Download className="w-4 h-4" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onClick={onExportObsidian}>To an Obsidian vault...</DropdownMenuItem>
          <DropdownMenuItem
            onClick={() =>
              downloadFile(exportTreeAsMarkdown(nodes), "kervana-export.md", "text/markdown")
            }
          >
            One markdown file
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <IconButton label={isDark ? "Light mode" : "Dark mode"} onClick={onToggleDarkMode}>
        {isDark ? <Sun /> : <Moon />}
      </IconButton>
    </div>
  );
}

function IconButton({
  label,
  children,
  ...props
}: { label: string; children: React.ReactNode; onClick: () => void; disabled?: boolean }) {
  return (
    <Button
      size="sm"
      variant="ghost"
      aria-label={label}
      title={label}
      className="h-8 w-8 p-0 shrink-0 [&_svg]:w-4 [&_svg]:h-4"
      {...props}
    >
      {children}
    </Button>
  );
}

function SearchBox() {
  const selectNode = useStore((s) => s.selectNode);
  const pushError = useErrorStore((s) => s.pushError);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<MarketNodeData[]>([]);
  const latest = useRef("");

  const search = async (text: string) => {
    setQuery(text);
    latest.current = text;
    if (!text.trim()) return setResults([]);
    try {
      const found = await searchNodes(text.trim());
      // A slow answer to an earlier keystroke must not replace a newer one.
      if (latest.current === text) setResults(found);
    } catch (err) {
      pushError(String(err), "search");
    }
  };

  return (
    <div className="flex-1 min-w-32 max-w-md relative mx-auto">
      <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-muted-foreground" />
      <Input
        value={query}
        onChange={(e) => search(e.target.value)}
        onKeyDown={(e) => e.key === "Escape" && search("")}
        placeholder="Search niches..."
        className="pl-10 h-8"
      />
      {query.trim() !== "" && (
        <div className="absolute top-full left-0 right-0 mt-1 bg-popover border rounded-md shadow-lg max-h-64 overflow-y-auto z-50">
          {results.length === 0 && (
            <p className="px-4 py-2 text-sm text-muted-foreground">Nothing found</p>
          )}
          {results.map((node) => (
            <button
              type="button"
              key={node.id}
              onClick={() => {
                selectNode(node.id);
                search("");
              }}
              className="w-full text-left px-4 py-2 hover:bg-muted flex items-center gap-2"
            >
              <div
                className="w-3 h-3 rounded-full shrink-0"
                style={{ backgroundColor: node.color }}
              />
              <div className="flex-1 min-w-0">
                <div className="text-sm font-medium truncate">{node.label}</div>
                <div className="text-xs text-muted-foreground capitalize">
                  {node.level.replace("-", " ")}
                </div>
              </div>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
