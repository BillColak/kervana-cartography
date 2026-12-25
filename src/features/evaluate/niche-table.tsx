import { Button } from "@/components/ui/button";
import { SCORED_COUNT, scoreBand } from "@/lib/score";
import { useStore } from "@/lib/store";
import { pathTo } from "@/lib/tree";
import { cn } from "@/lib/utils";
import { UserRound } from "lucide-react";

/** Every niche side by side, best fit first. */
export function NicheTable({ onEditFounder }: { onEditFounder: () => void }) {
  const { nodes, selectNode } = useStore();
  const rank = (score?: number | null) => score ?? -1;
  const niches = nodes
    .filter((n) => n.level !== "root")
    .sort(
      (a, b) =>
        rank(b.fitScore) - rank(a.fitScore) ||
        rank(b.validationScore) - rank(a.validationScore) ||
        b.painPoints.length - a.painPoints.length ||
        a.label.localeCompare(b.label),
    );
  const evaluated = niches.filter((n) => n.fitScore != null).length;

  return (
    <>
      <header className="flex items-start gap-4">
        <div className="flex-1">
          <h1 className="text-2xl font-semibold">Which niche suits you?</h1>
          <p className="text-sm text-muted-foreground">
            {evaluated === 0
              ? "Pick a niche to run it through the frameworks. The ones you evaluate move to the top."
              : `${evaluated} evaluated, best fit first. Compare scores with care when they rest on different frameworks.`}
          </p>
        </div>
        <Button size="sm" variant="outline" onClick={onEditFounder} className="gap-1.5">
          <UserRound className="w-4 h-4" />
          Your profile
        </Button>
      </header>
      <table className="w-full text-sm">
        <thead>
          <tr className="border-b text-left text-xs text-muted-foreground">
            <th className="p-2 font-medium">Niche</th>
            <th className="p-2 font-medium">Fit</th>
            <th className="p-2 font-medium">Validation</th>
            <th className="p-2 font-medium">Competition</th>
            <th className="p-2 font-medium">Pain points</th>
          </tr>
        </thead>
        <tbody className="divide-y">
          {niches.map((n) => {
            const band = n.fitScore != null ? scoreBand(n.fitScore, n.fitBasis ?? 0) : null;
            return (
              <tr key={n.id} className="hover:bg-muted/50">
                <td className="p-2">
                  <button
                    type="button"
                    onClick={() => selectNode(n.id)}
                    className="text-left font-medium hover:underline"
                  >
                    {n.label}
                  </button>
                  <div className="text-xs text-muted-foreground">
                    {pathTo(nodes, n.id)
                      .slice(1, -1)
                      .map((p) => p.label)
                      .join(" / ")}
                  </div>
                </td>
                <td className={cn("p-2 tabular-nums", band?.text)}>
                  {band ? (
                    <>
                      {n.fitScore} {band.label}
                      <div className="text-xs text-muted-foreground">
                        {n.fitBasis} of {SCORED_COUNT} frameworks
                      </div>
                    </>
                  ) : (
                    "–"
                  )}
                </td>
                <td className="p-2 tabular-nums">{n.validationScore ?? "–"}</td>
                <td className="p-2 capitalize">{n.competition ?? "–"}</td>
                <td className="p-2 tabular-nums">{n.painPoints.length || "–"}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </>
  );
}
