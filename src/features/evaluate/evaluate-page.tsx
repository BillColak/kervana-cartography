import type { FrameworkId } from "@/actions/evaluate";
import { Button } from "@/components/ui/button";
import frameworks from "@/data/frameworks.json";
import { useEvaluateStore } from "@/lib/evaluate-store";
import { scoreBand } from "@/lib/score";
import { useStore } from "@/lib/store";
import { pathTo } from "@/lib/tree";
import { cn } from "@/lib/utils";
import type { MarketNodeData } from "@/types/market";
import { ArrowLeft, Loader2, Play, UserRound } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { FounderDialog } from "./founder-dialog";
import { FrameworkView } from "./framework-view";
import { NicheTable } from "./niche-table";

/** The 24 Steps count as the tenth framework once they are all accepted. */
const FRAMEWORK_COUNT = frameworks.length + 1;

export function EvaluatePage() {
  const node = useStore((s) => s.nodes.find((n) => n.id === s.selectedNodeId));
  const { founder, loadFounder } = useEvaluateStore();
  const [founderOpen, setFounderOpen] = useState(false);

  useEffect(() => {
    loadFounder();
  }, [loadFounder]);

  return (
    <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-5xl p-6 space-y-5">
        {founder === null && (
          <div className="flex flex-wrap items-center gap-3 rounded-lg border border-amber-500/50 bg-amber-500/10 p-3 text-sm">
            <span className="flex-1 min-w-60">
              Tell the app who you are first. The score measures how well a niche fits <em>you</em>,
              so without your profile the AI assumes a founder with no special advantages.
            </span>
            <Button size="sm" onClick={() => setFounderOpen(true)}>
              Fill in your profile
            </Button>
          </div>
        )}
        {node ? (
          <NicheEvaluation key={node.id} node={node} onEditFounder={() => setFounderOpen(true)} />
        ) : (
          <NicheTable onEditFounder={() => setFounderOpen(true)} />
        )}
      </div>
      {founderOpen && <FounderDialog onClose={() => setFounderOpen(false)} />}
    </div>
  );
}

function NicheEvaluation({
  node,
  onEditFounder,
}: { node: MarketNodeData; onEditFounder: () => void }) {
  const { nodes, selectNode, setMode } = useStore();
  const { evaluations, running, load, run, edit } = useEvaluateStore();
  const [openId, setOpenId] = useState<FrameworkId>("swot");
  const [runningAll, setRunningAll] = useState(false);
  const mounted = useRef(true);

  useEffect(() => {
    mounted.current = true;
    load(node.id);
    return () => {
      mounted.current = false;
    };
  }, [node.id, load]);

  const evaluation = evaluations[node.id];
  const results = new Map(evaluation?.results.map((r) => [r.framework as string, r]));
  const isRunning = (id: string) => running.includes(`${node.id}/${id}`);
  const missing = frameworks.filter((f) => !results.has(f.id));
  const done = results.size + (evaluation?.acceptedSteps === 24 ? 1 : 0);
  const fit = evaluation?.fitScore ?? null;
  const band = fit === null ? null : scoreBand(fit);
  const open = frameworks.find((f) => f.id === openId) ?? frameworks[0];
  const result = results.get(open.id);

  const runAll = async () => {
    setRunningAll(true);
    // One after the other, stopping at the first failure or when you leave the page.
    for (const f of missing) {
      if (!mounted.current) return;
      setOpenId(f.id as FrameworkId);
      if (!(await run(node.id, f.id as FrameworkId))) break;
    }
    setRunningAll(false);
  };

  return (
    <>
      <header className="flex flex-wrap items-start gap-6">
        <div className="flex-1 min-w-64">
          <button
            type="button"
            onClick={() => selectNode(null)}
            className="flex items-center gap-1 text-xs text-muted-foreground hover:text-foreground"
          >
            <ArrowLeft className="w-3 h-3" /> All niches
          </button>
          <h1 className="mt-1 text-2xl font-semibold">{node.label}</h1>
          <p className="text-sm text-muted-foreground">
            {pathTo(nodes, node.id)
              .slice(0, -1)
              .map((n) => n.label)
              .join(" / ")}
          </p>
          <div className="mt-3 flex flex-wrap gap-2">
            {missing.length > 0 && (
              <Button size="sm" onClick={runAll} disabled={runningAll} className="gap-1.5">
                {runningAll ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : (
                  <Play className="w-4 h-4" />
                )}
                {runningAll
                  ? "Running..."
                  : missing.length === frameworks.length
                    ? "Run all"
                    : `Run the other ${missing.length}`}
              </Button>
            )}
            <Button size="sm" variant="outline" onClick={onEditFounder} className="gap-1.5">
              <UserRound className="w-4 h-4" />
              Your profile
            </Button>
            <Button size="sm" variant="outline" onClick={() => setMode("execute")}>
              Plan the 24 steps
            </Button>
          </div>
        </div>

        <div className="w-56 rounded-xl border p-4" aria-label="Founder-market fit">
          <div className="text-xs text-muted-foreground">Founder-market fit</div>
          <div className="text-4xl font-semibold">
            {fit ?? "–"}
            {fit !== null && (
              <span className="text-base font-normal text-muted-foreground">/100</span>
            )}
          </div>
          <div className={cn("text-sm font-medium", band?.text)}>
            {band?.label ?? "Not evaluated yet"}
          </div>
          <div className="mt-2 h-1.5 rounded bg-muted">
            <div className={cn("h-full rounded", band?.bar)} style={{ width: `${fit ?? 0}%` }} />
          </div>
          <div className="mt-2 text-xs text-muted-foreground">
            From {done} of {FRAMEWORK_COUNT} frameworks. AI estimates, not checked facts.
          </div>
        </div>
      </header>

      <div className="flex flex-col gap-5 md:flex-row">
        <nav aria-label="Frameworks" className="md:w-60 shrink-0 space-y-1">
          {frameworks.map((f) => (
            <button
              key={f.id}
              type="button"
              aria-current={f.id === open.id ? "true" : undefined}
              onClick={() => setOpenId(f.id as FrameworkId)}
              className={cn(
                "flex w-full items-center gap-2 rounded-md px-3 py-2 text-left text-sm hover:bg-muted",
                f.id === open.id && "bg-muted font-medium",
              )}
            >
              <span className="flex-1">{f.name}</span>
              {isRunning(f.id) ? (
                <Loader2 className="w-4 h-4 animate-spin" aria-label="Running" />
              ) : (
                <span className="tabular-nums text-muted-foreground">
                  {results.get(f.id)?.score ?? "–"}
                </span>
              )}
            </button>
          ))}
          <button
            type="button"
            onClick={() => setMode("execute")}
            className="flex w-full items-center gap-2 rounded-md px-3 py-2 text-left text-sm hover:bg-muted"
          >
            <span className="flex-1">24 Steps</span>
            <span className="tabular-nums text-muted-foreground">
              {evaluation?.acceptedSteps ?? 0}/24
            </span>
          </button>
        </nav>

        <section className="flex-1 min-w-0 rounded-xl border p-5 space-y-4">
          <div className="flex items-start gap-3">
            <div className="flex-1">
              <h2 className="text-lg font-semibold">{open.name}</h2>
              <p className="text-sm text-muted-foreground">
                {open.question} Counts for {open.weight}% of the fit score.
              </p>
            </div>
            {result && <div className="text-2xl font-semibold tabular-nums">{result.score}</div>}
            <Button
              size="sm"
              variant={result ? "outline" : "default"}
              disabled={isRunning(open.id)}
              onClick={() => {
                if (
                  result?.model === "edited" &&
                  !window.confirm(
                    "You changed this analysis by hand. Running it again replaces your changes.",
                  )
                )
                  return;
                run(node.id, open.id as FrameworkId);
              }}
            >
              {isRunning(open.id) ? "Running..." : result ? "Run again" : "Run"}
            </Button>
          </div>

          {result ? (
            <>
              <p className="text-sm">{result.data.summary}</p>
              <FrameworkView
                framework={open.id as FrameworkId}
                data={result.data}
                onChange={(data) => edit(node.id, open.id as FrameworkId, data)}
              />
              <p className="text-xs text-muted-foreground">
                {result.model === "edited" ? "Edited by you" : `Written by ${result.model}`} on{" "}
                {new Date(result.updatedAt).toLocaleDateString()}. Change any number and the score
                follows.
              </p>
            </>
          ) : (
            <p className="py-10 text-center text-sm text-muted-foreground">
              {isRunning(open.id) ? "This takes up to a minute." : "Not run yet."}
            </p>
          )}
        </section>
      </div>
    </>
  );
}
