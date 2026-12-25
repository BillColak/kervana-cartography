import { type EmbeddingStatus, getEmbeddingStatus } from "@/actions/embeddings";
import { useErrorStore } from "@/lib/error-store";
import { useEvaluateStore } from "@/lib/evaluate-store";
import { useResearchStore } from "@/lib/research-store";
import { useStore } from "@/lib/store";
import { cn } from "@/lib/utils";
import { invoke } from "@tauri-apps/api/core";
import { Loader2, Sparkles } from "lucide-react";
import { useEffect, useState } from "react";

interface AiProviderInfo {
  provider: string | null;
  available: boolean;
}

export function StatusBar() {
  const nodes = useStore((s) => s.nodes);
  const selected = useStore((s) => s.nodes.find((n) => n.id === s.selectedNodeId));
  const running =
    useResearchStore((s) => Object.keys(s.running).length) +
    useEvaluateStore((s) => s.running.length);
  const [ai, setAi] = useState<AiProviderInfo | null>(null);
  const [indexed, setIndexed] = useState<EmbeddingStatus | null>(null);
  const pushError = useErrorStore((s) => s.pushError);

  // Checked again after each AI call: a refused key makes the app switch to the next one.
  // biome-ignore lint/correctness/useExhaustiveDependencies: running is the trigger
  useEffect(() => {
    invoke<AiProviderInfo>("get_ai_provider")
      .then(setAi)
      .catch((err) => {
        pushError(String(err), "get AI provider");
        setAi({ provider: null, available: false });
      });
  }, [pushError, running]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new or deleted niche is the trigger
  useEffect(() => {
    getEmbeddingStatus()
      .then(setIndexed)
      .catch((err) => pushError(String(err), "refresh the index status"));
  }, [nodes.length, pushError]);

  return (
    <div className="h-7 shrink-0 bg-gray-100 dark:cosmic-panel border-t border-gray-200 dark:border-border px-4 flex items-center gap-4 text-[11px] text-muted-foreground select-none whitespace-nowrap overflow-hidden">
      <span
        className={cn(
          "flex items-center gap-1",
          ai?.available && "text-purple-600 dark:text-purple-400",
        )}
        title={ai?.available ? undefined : "No API key set. Add one to the .env file and restart."}
      >
        <Sparkles className="w-3 h-3" />
        {ai?.available ? `AI: ${ai.provider}` : "AI: no key"}
      </span>
      {running > 0 && (
        <span className="flex items-center gap-1 text-blue-600 dark:text-blue-400">
          <Loader2 className="w-3 h-3 animate-spin" />
          {running} running
        </span>
      )}
      {indexed && (
        <span title="The AI can use indexed niches as background for related ones">
          {indexed.embeddedNodes} of {indexed.totalNodes} niches indexed
        </span>
      )}
      {selected && <span className="ml-auto truncate">{selected.label}</span>}
    </div>
  );
}
