import { getEdges } from "@/actions/edges";
import { getAllNodes } from "@/actions/nodes";
import { AddNodeDialog } from "@/features/canvas/add-node-dialog";
import { MarketCanvas } from "@/features/canvas/market-canvas";
import { NoteEditor } from "@/features/editor/note-editor";
import { ErrorToast } from "@/features/errors/error-toast";
import { EvaluatePage } from "@/features/evaluate/evaluate-page";
import { ExecutePage } from "@/features/execute/execute-page";
import { ExportDialog } from "@/features/export/export-dialog";
import { ImportDialog } from "@/features/import/import-dialog";
import { ResearchPanel } from "@/features/research/research-panel";
import { AppSidebar } from "@/features/sidebar/app-sidebar";
import { StatsPanel } from "@/features/stats/stats-panel";
import { StatusBar } from "@/features/statusbar/status-bar";
import { AppToolbar } from "@/features/toolbar/app-toolbar";
import { useDarkMode } from "@/hooks/use-dark-mode";
import { useKeyboardShortcuts } from "@/hooks/use-keyboard-shortcuts";
import { useErrorStore } from "@/lib/error-store";
import { useStore } from "@/lib/store";
import { useCallback, useEffect, useState } from "react";

function App() {
  const {
    selectedNodeId,
    mode,
    view,
    sidebarOpen,
    showResearch,
    addDialogOpen,
    setAddDialogOpen,
    setNodes,
    setEdges,
  } = useStore();
  const { isDark, toggle: toggleDarkMode } = useDarkMode();
  const [fitViewTrigger, setFitViewTrigger] = useState(0);
  const [autoLayoutTrigger, setAutoLayoutTrigger] = useState(0);
  const [showStats, setShowStats] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);
  const pushError = useErrorStore((s) => s.pushError);

  const fitView = useCallback(() => setFitViewTrigger((p) => p + 1), []);
  useKeyboardShortcuts(fitView);

  const loadMap = useCallback(async () => {
    try {
      const [nodes, edges] = await Promise.all([getAllNodes(), getEdges()]);
      setNodes(nodes);
      setEdges(edges);
    } catch (err) {
      pushError(String(err), "load the map");
    }
  }, [setNodes, setEdges, pushError]);

  useEffect(() => {
    loadMap();
  }, [loadMap]);

  return (
    <div className="h-screen w-screen flex flex-col overflow-hidden bg-background text-foreground">
      <div className="flex-1 flex overflow-hidden">
        {sidebarOpen && <AppSidebar />}

        <div className="flex-1 min-w-0 flex flex-col">
          <AppToolbar
            onFitView={fitView}
            onAutoLayout={() => setAutoLayoutTrigger((p) => p + 1)}
            onToggleStats={() => setShowStats((p) => !p)}
            showStats={showStats}
            onImport={() => setImportOpen(true)}
            onExportObsidian={() => setExportOpen(true)}
            isDark={isDark}
            onToggleDarkMode={toggleDarkMode}
          />

          <main className="flex-1 flex overflow-hidden">
            {mode === "evaluate" && <EvaluatePage />}
            {mode === "execute" && <ExecutePage />}
            {mode === "explore" && (
              <>
                <div className="flex-1 min-w-0">
                  <MarketCanvas
                    onFitView={fitView}
                    fitViewTrigger={fitViewTrigger}
                    autoLayoutTrigger={autoLayoutTrigger}
                  />
                </div>
                {selectedNodeId && view === "split" && (
                  <div className="w-96 shrink-0">
                    <NoteEditor />
                  </div>
                )}
                {showResearch && (
                  <div className="w-80 shrink-0">
                    <ResearchPanel />
                  </div>
                )}
                {showStats && (
                  <div className="w-80 shrink-0 border-l">
                    <StatsPanel />
                  </div>
                )}
              </>
            )}
          </main>
        </div>
      </div>

      <StatusBar />
      <ErrorToast />
      <AddNodeDialog
        open={addDialogOpen}
        onOpenChange={setAddDialogOpen}
        parentId={selectedNodeId}
      />
      <ExportDialog open={exportOpen} onOpenChange={setExportOpen} />
      <ImportDialog
        open={importOpen}
        onOpenChange={setImportOpen}
        onImportComplete={async (replaced) => {
          await loadMap();
          // Cards here are taller than in Obsidian and would overlap. The layout needs their drawn size.
          if (replaced) setTimeout(() => setAutoLayoutTrigger((p) => p + 1), 300);
          else fitView();
        }}
      />
    </div>
  );
}

export default App;
