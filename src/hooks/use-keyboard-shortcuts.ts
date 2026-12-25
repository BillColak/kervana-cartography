import { confirmDelete } from "@/lib/node-actions";
import { useStore } from "@/lib/store";
import { useEffect } from "react";

export function useKeyboardShortcuts(onFitView: () => void) {
  useEffect(() => {
    function handleKeyDown(e: KeyboardEvent) {
      // Don't trigger shortcuts when typing, or behind an open dialog
      const target = e.target as HTMLElement;
      if (
        target.isContentEditable ||
        target.closest("input, textarea, select, [role=dialog], [role=menu], [role=listbox]")
      ) {
        return;
      }

      const s = useStore.getState();
      const run = {
        n: () => s.setAddDialogOpen(true),
        f: () => document.querySelector<HTMLInputElement>('input[placeholder^="Search"]')?.focus(),
        e: () => s.setView(s.view === "split" ? "canvas" : "split"),
        "\\": s.toggleSidebar,
        l: onFitView,
        r: () => s.setShowResearch(!s.showResearch),
      }[e.key];

      if ((e.ctrlKey || e.metaKey) && run) {
        e.preventDefault();
        run();
      } else if (e.key === "Escape") {
        s.selectNode(null);
      } else if (e.key === "Delete" && s.selectedNodeId && s.mode === "explore") {
        confirmDelete(s.selectedNodeId);
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [onFitView]);
}
