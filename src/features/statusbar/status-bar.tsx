import type { EmbeddingStatus } from "@/actions/embeddings";
import { getEmbeddingStatus } from "@/actions/embeddings";
import { useErrorStore } from "@/lib/error-store";
import { useEvaluateStore } from "@/lib/evaluate-store";
import { countWords } from "@/lib/notes";
import { useResearchStore } from "@/lib/research-store";
import { useStore } from "@/lib/store";
import { pathTo } from "@/lib/tree";
import { cn } from "@/lib/utils";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  AlertCircle,
  CheckCircle2,
  Circle,
  Clock,
  Database,
  FileText,
  Layers,
  Loader2,
  Network,
  Sparkles,
  Tag,
  Target,
  Users,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";

interface AiProviderInfo {
  provider: string | null;
  available: boolean;
}

export function StatusBar() {
  const { nodes, selectedNodeId } = useStore();
  const runningJobs =
    useResearchStore((s) => Object.keys(s.running).length) +
    useEvaluateStore((s) => s.running.length);
  const [aiProvider, setAiProvider] = useState<AiProviderInfo | null>(null);
  const [embeddingStatus, setEmbeddingStatus] = useState<EmbeddingStatus | null>(null);
  const pushError = useErrorStore((s) => s.pushError);

  // Checked again after each AI call: a refused key makes the app switch to the next one.
  // biome-ignore lint/correctness/useExhaustiveDependencies: runningJobs is the trigger
  useEffect(() => {
    invoke<AiProviderInfo>("get_ai_provider")
      .then(setAiProvider)
      .catch((err) => {
        pushError(String(err), "get AI provider");
        setAiProvider({ provider: null, available: false });
      });
  }, [pushError, runningJobs]);

  // Refresh embedding status when nodes change
  useEffect(() => {
    getEmbeddingStatus()
      .then(setEmbeddingStatus)
      .catch((err) => pushError(String(err), "refresh embedding status"));
  }, [nodes.length, pushError]);

  const selectedNode = nodes.find((n) => n.id === selectedNodeId);

  // Compute stats
  const totalTags = nodes.reduce((acc, n) => acc + n.tags.length, 0);
  const totalPainPoints = nodes.reduce((acc, n) => acc + n.painPoints.length, 0);
  const totalAudiences = nodes.reduce((acc, n) => acc + n.audiences.length, 0);

  const completedNodes = nodes.filter((n) => n.researchStatus === "complete").length;
  const inProgressNodes = nodes.filter((n) => n.researchStatus === "in-progress").length;
  const notStartedNodes = nodes.filter((n) => n.researchStatus === "not-started").length;

  const scoredNodes = nodes.filter((n) => (n.validationScore ?? 0) > 0);
  const avgScore =
    scoredNodes.length > 0
      ? Math.round(
          scoredNodes.reduce((a, n) => a + (n.validationScore ?? 0), 0) / scoredNodes.length,
        )
      : 0;

  const maxDepth = useMemo(
    () => Math.max(0, ...nodes.map((n) => pathTo(nodes, n.id).length - 1)),
    [nodes],
  );

  return (
    <div className="h-7 bg-gray-100 dark:cosmic-panel border-t border-gray-200 dark:border-border px-3 flex items-center gap-0 text-[11px] text-gray-500 dark:text-muted-foreground select-none overflow-x-auto">
      {/* AI Provider Status */}
      <StatusItem
        icon={
          aiProvider?.available ? (
            <Sparkles className="w-3 h-3 text-purple-500" />
          ) : (
            <Sparkles className="w-3 h-3 text-gray-400" />
          )
        }
        label={aiProvider?.available ? `AI: ${aiProvider.provider}` : "AI: offline"}
        className={aiProvider?.available ? "text-purple-600 dark:text-purple-400" : "text-gray-400"}
        tooltip={
          aiProvider?.available
            ? `Connected to ${aiProvider.provider}`
            : "No API key set. Add one to the .env file and restart."
        }
      />

      {/* RAG / Embedding Status */}
      {embeddingStatus && (
        <StatusItem
          icon={<Database className="w-3 h-3" />}
          label={`RAG: ${embeddingStatus.embeddedNodes}/${embeddingStatus.totalNodes} (${embeddingStatus.coverage}%)`}
          className={
            embeddingStatus.coverage >= 100
              ? "text-green-600 dark:text-green-400"
              : embeddingStatus.coverage > 0
                ? "text-yellow-600 dark:text-yellow-400"
                : ""
          }
          tooltip={`${embeddingStatus.embeddedNodes} of ${embeddingStatus.totalNodes} nodes embedded for RAG`}
        />
      )}

      <Divider />

      {/* Research Jobs */}
      {runningJobs > 0 ? (
        <StatusItem
          icon={<Loader2 className="w-3 h-3 animate-spin text-blue-500" />}
          label={`${runningJobs} job${runningJobs > 1 ? "s" : ""} running`}
          className="text-blue-600 dark:text-blue-400"
        />
      ) : (
        <StatusItem icon={<Activity className="w-3 h-3" />} label="Idle" />
      )}

      <Divider />

      {/* Tree Stats */}
      <StatusItem icon={<Network className="w-3 h-3" />} label={`${nodes.length} nodes`} />
      <StatusItem icon={<Layers className="w-3 h-3" />} label={`Depth ${maxDepth}`} />

      <Divider />

      {/* Research Progress */}
      <StatusItem
        icon={<CheckCircle2 className="w-3 h-3 text-green-500" />}
        label={`${completedNodes}`}
        tooltip={`${completedNodes} complete`}
      />
      <StatusItem
        icon={<Clock className="w-3 h-3 text-yellow-500" />}
        label={`${inProgressNodes}`}
        tooltip={`${inProgressNodes} in progress`}
      />
      <StatusItem
        icon={<Circle className="w-3 h-3 text-gray-400" />}
        label={`${notStartedNodes}`}
        tooltip={`${notStartedNodes} not started`}
      />

      {avgScore > 0 && (
        <>
          <Divider />
          <StatusItem
            icon={<Target className="w-3 h-3" />}
            label={`Avg score: ${avgScore}`}
            className={
              avgScore >= 70
                ? "text-green-600 dark:text-green-400"
                : avgScore >= 40
                  ? "text-yellow-600 dark:text-yellow-400"
                  : "text-red-500"
            }
          />
        </>
      )}

      <Divider />

      {/* Data counts */}
      <StatusItem icon={<Tag className="w-3 h-3" />} label={`${totalTags} tags`} />
      <StatusItem icon={<AlertCircle className="w-3 h-3" />} label={`${totalPainPoints} pains`} />
      <StatusItem icon={<Users className="w-3 h-3" />} label={`${totalAudiences} audiences`} />

      {/* Spacer */}
      <div className="flex-1" />

      {/* Right side: Selected node info */}
      {selectedNode && (
        <>
          <StatusItem
            icon={
              <div
                className="w-2.5 h-2.5 rounded-full"
                style={{ backgroundColor: selectedNode.color }}
              />
            }
            label={selectedNode.label}
            className="font-medium text-gray-700 dark:text-gray-300 max-w-[150px] truncate"
          />
          <StatusItem
            icon={<FileText className="w-3 h-3" />}
            label={`${selectedNode.markdown.length > 0 ? `${countWords(selectedNode.markdown)} words` : "empty"}`}
          />
          <StatusItem
            icon={
              <div
                className={cn(
                  "w-2 h-2 rounded-full",
                  selectedNode.researchStatus === "complete"
                    ? "bg-green-500"
                    : selectedNode.researchStatus === "in-progress"
                      ? "bg-yellow-500"
                      : "bg-gray-400",
                )}
              />
            }
            label={selectedNode.researchStatus.replace("-", " ")}
            className="capitalize"
          />
        </>
      )}
    </div>
  );
}

function StatusItem({
  icon,
  label,
  className,
  tooltip,
}: {
  icon: React.ReactNode;
  label: string;
  className?: string;
  tooltip?: string;
}) {
  return (
    <div
      className={cn(
        "flex items-center gap-1 px-1.5 py-0.5 rounded hover:bg-gray-200/50 dark:hover:bg-gray-700/50 whitespace-nowrap",
        className,
      )}
      title={tooltip || label}
    >
      {icon}
      <span>{label}</span>
    </div>
  );
}

function Divider() {
  return <div className="w-px h-3.5 bg-gray-300 dark:bg-gray-600 mx-0.5" />;
}
