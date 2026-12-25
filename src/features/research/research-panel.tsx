import type {
  PainPointResult,
  ResearchType,
  SubNicheSuggestion,
  ValidationResult,
} from "@/actions/research";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { addSuggestion } from "@/lib/node-actions";
import { latestResult, useResearchStore } from "@/lib/research-store";
import { useStore } from "@/lib/store";
import type { MarketNodeData } from "@/types/market";
import { Brain, Check, Loader2, Plus, Target } from "lucide-react";
import { useEffect, useState } from "react";

export function ResearchPanel() {
  const node = useStore((s) => s.nodes.find((n) => n.id === s.selectedNodeId));
  const { running, results, run, loadResults } = useResearchStore();
  const [tab, setTab] = useState<ResearchType>("EXPAND");
  const nodeId = node?.id;
  const active = nodeId ? running[nodeId] : undefined;

  useEffect(() => {
    if (nodeId) loadResults(nodeId);
  }, [nodeId, loadResults]);

  // Started from the right-click menu: show the tab the answer will appear in.
  useEffect(() => {
    if (active) setTab(active);
  }, [active]);

  if (!node) {
    return (
      <div className="flex items-center justify-center h-full border-l text-muted-foreground p-4">
        Select a node to run AI research
      </div>
    );
  }

  const jobs = results[node.id];
  const runButton = (label: string, type: ResearchType) => (
    <Button
      onClick={() => run(node.id, type)}
      disabled={!!active}
      className="w-full"
      variant="outline"
    >
      {active === type ? (
        <Loader2 className="w-4 h-4 mr-2 animate-spin" />
      ) : (
        <Brain className="w-4 h-4 mr-2" />
      )}
      {active === type ? "Researching..." : label}
    </Button>
  );

  return (
    <div className="h-full flex flex-col bg-background border-l overflow-y-auto">
      <div className="p-4 border-b">
        <h3 className="font-semibold flex items-center gap-2">
          <Brain className="w-4 h-4" />
          AI Research
        </h3>
        <p className="text-sm text-muted-foreground mt-1">{node.label}</p>
        <p className="text-xs text-muted-foreground mt-1">
          The AI's own estimates. It can't look things up, so check before you rely on them.
        </p>
      </div>

      <Tabs
        value={tab}
        onValueChange={(v) => setTab(v as ResearchType)}
        className="flex-1 px-4 pt-3"
      >
        <TabsList className="w-full">
          <TabsTrigger value="EXPAND" className="flex-1 text-xs px-2">
            Sub-Niches
          </TabsTrigger>
          <TabsTrigger value="PAIN_POINTS" className="flex-1 text-xs px-2">
            Pain Points
          </TabsTrigger>
          <TabsTrigger value="VALIDATE" className="flex-1 text-xs px-2">
            Validation
          </TabsTrigger>
        </TabsList>

        <TabsContent value="EXPAND" className="py-3 space-y-3">
          {runButton("Suggest sub-niches", "EXPAND")}
          <Suggestions
            parent={node}
            suggestions={
              latestResult<{ suggestions: SubNicheSuggestion[] }>(jobs, "EXPAND")?.suggestions ?? []
            }
          />
        </TabsContent>

        <TabsContent value="PAIN_POINTS" className="py-3 space-y-3">
          {runButton("Find pain points", "PAIN_POINTS")}
          {latestResult<{ pain_points: PainPointResult[] }>(jobs, "PAIN_POINTS")?.pain_points.map(
            (p) => (
              <Card key={p.frustration}>
                <CardHeader className="pb-2">
                  <CardTitle className="text-sm">{p.frustration}</CardTitle>
                  <Badge
                    variant={p.severity >= 7 ? "destructive" : "secondary"}
                    className="w-fit text-xs"
                  >
                    Severity {Math.round(p.severity)}/10
                  </Badge>
                </CardHeader>
                <CardContent className="space-y-2 text-xs text-muted-foreground">
                  <p>
                    Might sound like: <span className="italic">&ldquo;{p.user_quote}&rdquo;</span>
                  </p>
                  <p>{p.why_solutions_fail}</p>
                </CardContent>
              </Card>
            ),
          )}
        </TabsContent>

        <TabsContent value="VALIDATE" className="py-3 space-y-3">
          {runButton("Validate niche", "VALIDATE")}
          <Validation
            result={latestResult<{ validation: ValidationResult }>(jobs, "VALIDATE")?.validation}
          />
        </TabsContent>
      </Tabs>
    </div>
  );
}

function Suggestions({
  parent,
  suggestions,
}: { parent: MarketNodeData; suggestions: SubNicheSuggestion[] }) {
  const nodes = useStore((s) => s.nodes);
  const [adding, setAdding] = useState(false);
  const present = new Set(
    nodes.filter((n) => n.parentId === parent.id).map((n) => n.label.toLowerCase()),
  );
  const missing = suggestions.filter((s) => !present.has(s.label.toLowerCase()));

  const add = async (items: SubNicheSuggestion[]) => {
    setAdding(true);
    // One at a time: each needs to see where the one before it was put.
    for (const s of items) await addSuggestion(parent, s);
    setAdding(false);
  };

  return (
    <>
      {missing.length > 1 && (
        <Button size="sm" className="w-full gap-1.5" disabled={adding} onClick={() => add(missing)}>
          <Plus className="w-4 h-4" />
          Add all {missing.length} to the map
        </Button>
      )}
      {suggestions.map((s) => (
        <Card key={s.label}>
          <CardHeader className="pb-2">
            <div className="flex items-start justify-between gap-2">
              <CardTitle className="text-sm">{s.label}</CardTitle>
              {present.has(s.label.toLowerCase()) ? (
                <span className="flex items-center gap-1 text-xs text-muted-foreground">
                  <Check className="w-3 h-3" /> On the map
                </span>
              ) : (
                <Button
                  size="sm"
                  variant="outline"
                  className="h-6 px-2 text-xs"
                  disabled={adding}
                  aria-label={`Add ${s.label}`}
                  onClick={() => add([s])}
                >
                  Add
                </Button>
              )}
            </div>
            <CardDescription className="text-xs">{s.description}</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2">
            <div className="flex flex-wrap gap-1">
              {s.competition_level && (
                <Badge variant="outline" className="text-xs">
                  {s.competition_level} competition
                </Badge>
              )}
              {s.keywords.slice(0, 3).map((k) => (
                <Badge key={k} variant="secondary" className="text-xs">
                  {k}
                </Badge>
              ))}
            </div>
            {s.pain_points.length > 0 && (
              <p className="text-xs text-muted-foreground">
                <Target className="w-3 h-3 inline mr-1" />
                {s.pain_points[0]}
              </p>
            )}
          </CardContent>
        </Card>
      ))}
    </>
  );
}

function Validation({ result }: { result?: ValidationResult }) {
  if (!result) return null;
  return (
    <Card>
      <CardHeader className="pb-2">
        <CardTitle className="text-lg">{Math.round(result.final_score)}/100</CardTitle>
      </CardHeader>
      <CardContent className="space-y-3">
        <ScoreBar label="Market depth" value={result.market_depth} />
        <ScoreBar label="Competition (lower is better)" value={result.competition_intensity} />
        <ScoreBar label="Pain severity" value={result.pain_severity} />
        <ScoreBar label="Monetization" value={result.monetization_potential} />
        <p className="text-xs text-muted-foreground">{result.summary}</p>
      </CardContent>
    </Card>
  );
}

/** `value` is 0-1. */
function ScoreBar({ label, value }: { label: string; value: number }) {
  return (
    <div className="space-y-1">
      <div className="flex justify-between text-xs">
        <span className="text-muted-foreground">{label}</span>
        <span className="font-medium">{(value * 10).toFixed(1)}/10</span>
      </div>
      <Progress value={value * 100} className="h-2" aria-label={label} />
    </div>
  );
}
