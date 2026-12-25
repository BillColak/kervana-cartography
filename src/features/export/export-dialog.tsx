import { exportObsidian } from "@/actions/import";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { cleanPath, rememberVaultPath, savedVaultPath } from "@/features/import/vault-path";
import { useState } from "react";

export function ExportDialog({
  open,
  onOpenChange,
}: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const [vaultPath, setVaultPath] = useState(savedVaultPath);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);

  const run = async () => {
    setBusy(true);
    try {
      const folder = await exportObsidian(cleanPath(vaultPath));
      rememberVaultPath(cleanPath(vaultPath));
      setMessage({ ok: true, text: `Saved to ${folder}` });
    } catch (err) {
      setMessage({ ok: false, text: String(err) });
    }
    setBusy(false);
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setMessage(null);
        onOpenChange(next);
      }}
    >
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Export to Obsidian</DialogTitle>
          <DialogDescription>
            Makes a new folder in your vault with one note per niche and a canvas of the map.
            Evaluations and accepted steps are included. Notes already in the vault are not touched.
          </DialogDescription>
        </DialogHeader>
        <div className="space-y-2 py-2">
          <Label htmlFor="export-vault">Vault folder</Label>
          <Input
            id="export-vault"
            value={vaultPath}
            onChange={(e) => setVaultPath(e.target.value)}
            placeholder="C:\Users\you\Obsidian\My Vault"
          />
          {message && (
            <p
              role="status"
              className={`text-sm break-words ${message.ok ? "text-green-700 dark:text-green-400" : "text-red-600 dark:text-red-400"}`}
            >
              {message.text}
            </p>
          )}
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            {message?.ok ? "Close" : "Cancel"}
          </Button>
          <Button onClick={run} disabled={busy || !vaultPath.trim()}>
            Export
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
