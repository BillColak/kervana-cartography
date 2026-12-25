import { invokeCommand } from "@/lib/tauri";

export interface ImportResult {
  nodesImported: number;
  edgesImported: number;
  filesRead: number;
  /** Left alone because they were imported before. */
  alreadyPresent: number;
  errors: string[];
}

/** Writes the map to a new folder in the vault and returns its path. */
export async function exportObsidian(vaultPath: string): Promise<string> {
  return invokeCommand<string>("export_obsidian", { vaultPath });
}

export async function importObsidianCanvas(
  canvasPath: string,
  vaultPath: string,
  clearExisting: boolean,
): Promise<ImportResult> {
  return invokeCommand<ImportResult>("import_obsidian_canvas", {
    canvasPath,
    vaultPath,
    clearExisting,
  });
}
