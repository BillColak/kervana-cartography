import type { FrameworkId } from "@/actions/evaluate";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";
import { BcgMatrix, Meter, RadarChart, StrategyCanvas } from "./charts";

// biome-ignore lint/suspicious/noExplicitAny: every framework has its own shape; the backend rejects bad ones
type Data = any;

/** Shows one finished analysis. Every rating can be changed; the score is worked out again on save. */
export function FrameworkView({
  framework,
  data,
  onChange,
}: { framework: FrameworkId; data: Data; onChange: (data: Data) => void }) {
  const set = (patch: Data) => onChange({ ...data, ...patch });
  const setItem = (list: string, index: number, patch: Data) =>
    set({
      [list]: data[list].map((item: Data, i: number) =>
        i === index ? { ...item, ...patch } : item,
      ),
    });

  switch (framework) {
    case "swot":
      return (
        <div className="grid gap-3 sm:grid-cols-2">
          {[
            ["strengths", "Strengths", "yours"],
            ["weaknesses", "Weaknesses", "yours"],
            ["opportunities", "Opportunities", "the market's"],
            ["threats", "Threats", "the market's"],
          ].map(([key, title, whose]) => (
            <section key={key} className="rounded-lg border p-3">
              <h4 className="text-sm font-semibold">
                {title} <span className="font-normal text-muted-foreground">({whose})</span>
              </h4>
              <ul className="mt-2 space-y-2">
                {data[key].map((item: Data, i: number) => (
                  <li key={item.point} className="flex items-start gap-2 text-sm">
                    <span className="flex-1">{item.point}</span>
                    <NumberField
                      label={`Impact of ${item.point}`}
                      value={item.impact}
                      onSave={(impact) => setItem(key, i, { impact })}
                    />
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      );

    case "vrio":
      return (
        <Table head={["Resource", "Valuable", "Rare", "Hard to copy", "Ready to use"]}>
          {data.resources.map((r: Data, i: number) => (
            <tr key={r.name}>
              <td className="p-2">
                <div className="font-medium">{r.name}</div>
                <div className="text-xs text-muted-foreground">{r.note}</div>
              </td>
              {(["valuable", "rare", "inimitable", "organized"] as const).map((key) => (
                <td key={key} className="p-2 text-center">
                  <input
                    type="checkbox"
                    aria-label={`${r.name}: ${key}`}
                    checked={!!r[key]}
                    onChange={(e) => setItem("resources", i, { [key]: e.target.checked })}
                    className="h-4 w-4 accent-violet-600"
                  />
                </td>
              ))}
            </tr>
          ))}
        </Table>
      );

    case "porters-5":
      return (
        <div className="flex flex-wrap items-start gap-6">
          <RadarChart items={data.forces} />
          <RatedList
            className="min-w-72 flex-1"
            hint="10 = badly hurts profits"
            items={data.forces}
            onRate={(i, score) => setItem("forces", i, { score })}
          />
        </div>
      );

    case "barriers":
      return (
        <RatedList
          meters
          hint="10 = nearly impossible for you. Some barrier is good: around 3 scores best, because it also keeps others out."
          items={data.barriers}
          onRate={(i, score) => setItem("barriers", i, { score })}
        />
      );

    case "tam-sam-som": {
      const sizes = [
        ["tam", "TAM", "Everyone who could buy", null],
        ["sam", "SAM", "The part you could serve", data.tam],
        ["som", "SOM", "What you could win in 3 years", data.sam],
      ] as const;
      return (
        <div className="space-y-4">
          <div className="grid gap-3 sm:grid-cols-3">
            {sizes.map(([key, name, meaning, of]) => (
              <div key={key} className="rounded-lg border p-3">
                <div className="text-xs text-muted-foreground">
                  {name}: {meaning}
                </div>
                <div className="my-1 text-2xl font-semibold">{money(data[key])}</div>
                <div className="text-xs text-muted-foreground mb-2">
                  a year
                  {of ? `, ${percent(data[key] / of)} of ${key === "sam" ? "TAM" : "SAM"}` : ""}
                </div>
                <NumberField
                  wide
                  label={`${name} in dollars`}
                  max={1e13}
                  min={0}
                  value={data[key]}
                  onSave={(v) => set({ [key]: v })}
                />
              </div>
            ))}
          </div>
          {data.method && <p className="text-sm">{data.method}</p>}
          <ul className="list-disc pl-5 text-sm text-muted-foreground">
            {data.assumptions?.map((a: string) => (
              <li key={a}>{a}</li>
            ))}
          </ul>
        </div>
      );
    }

    case "jtbd":
      return (
        <Table head={["Job", "Importance", "Served today", "Unmet"]}>
          {data.jobs.map((j: Data, i: number) => (
            <tr key={j.job}>
              <td className="p-2">
                {j.job} <span className="text-xs text-muted-foreground">({j.kind})</span>
              </td>
              <td className="p-2">
                <NumberField
                  label={`Importance of ${j.job}`}
                  value={j.importance}
                  onSave={(v) => setItem("jobs", i, { importance: v })}
                />
              </td>
              <td className="p-2">
                <NumberField
                  label={`How well served: ${j.job}`}
                  value={j.satisfaction}
                  onSave={(v) => setItem("jobs", i, { satisfaction: v })}
                />
              </td>
              <td className="p-2 w-32">
                <Meter value={Math.max(0, j.importance - j.satisfaction)} label="Unmet need" />
              </td>
            </tr>
          ))}
        </Table>
      );

    case "blue-ocean":
      return (
        <div className="space-y-4">
          <StrategyCanvas factors={data.factors} />
          <Table head={["Factor", "Industry", "You", "What to do"]}>
            {data.factors.map((f: Data, i: number) => (
              <tr key={f.name}>
                <td className="p-2 font-medium">{f.name}</td>
                <td className="p-2">
                  <NumberField
                    min={0}
                    label={`Industry: ${f.name}`}
                    value={f.industry}
                    onSave={(v) => setItem("factors", i, { industry: v })}
                  />
                </td>
                <td className="p-2">
                  <NumberField
                    min={0}
                    label={`You: ${f.name}`}
                    value={f.you}
                    onSave={(v) => setItem("factors", i, { you: v })}
                  />
                </td>
                <td className="p-2">
                  <span className="capitalize">{f.action}</span>
                  <span className="text-muted-foreground">. {f.why}</span>
                </td>
              </tr>
            ))}
          </Table>
        </div>
      );

    case "bcg":
      return (
        <div className="flex flex-wrap items-start gap-6">
          <BcgMatrix growth={data.marketGrowthPct} share={data.relativeShare} />
          <div className="min-w-60 flex-1 space-y-3 text-sm">
            <div className="flex items-center justify-between gap-3">
              Market growth, % a year
              <NumberField
                min={-50}
                max={500}
                step={0.5}
                label="Market growth"
                value={data.marketGrowthPct}
                onSave={(v) => set({ marketGrowthPct: v })}
              />
            </div>
            <div className="flex items-center justify-between gap-3">
              Share against the biggest rival (1 = equal)
              <NumberField
                min={0}
                max={1}
                step="any"
                label="Relative share"
                value={data.relativeShare}
                onSave={(v) => set({ relativeShare: v })}
              />
            </div>
            <p className="text-muted-foreground">{data.reason}</p>
          </div>
        </div>
      );

    case "lean-canvas":
      return (
        <div className="grid gap-2 sm:grid-cols-3">
          {[
            ["problem", "Problem"],
            ["customerSegments", "Customer segments"],
            ["uniqueValueProposition", "Unique value proposition"],
            ["solution", "Solution"],
            ["channels", "Channels"],
            ["revenueStreams", "Revenue streams"],
            ["costStructure", "Cost structure"],
            ["keyMetrics", "Key metrics"],
            ["unfairAdvantage", "Unfair advantage"],
          ].map(([key, title]) => (
            <label key={key} className="rounded-lg border p-3 text-sm">
              <span className="font-semibold">{title}</span>
              <textarea
                key={data[key]}
                defaultValue={data[key]}
                rows={5}
                placeholder="Empty"
                onBlur={(e) =>
                  e.target.value !== (data[key] ?? "") && set({ [key]: e.target.value })
                }
                className="mt-1 w-full resize-y rounded bg-transparent focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
              />
            </label>
          ))}
        </div>
      );
  }
}

function RatedList({
  items,
  hint,
  meters,
  className,
  onRate,
}: {
  items: { name: string; score: number; reason: string }[];
  hint: string;
  meters?: boolean;
  className?: string;
  onRate: (index: number, score: number) => void;
}) {
  return (
    <div className={className}>
      <p className="mb-2 text-xs text-muted-foreground">{hint}</p>
      <ul className="space-y-3">
        {items.map((item, i) => (
          <li key={item.name} className="flex items-start gap-3 text-sm">
            <div className="flex-1">
              <div className="font-medium">{item.name}</div>
              {meters && <Meter value={item.score} label={item.name} />}
              <div className="mt-1 text-xs text-muted-foreground">{item.reason}</div>
            </div>
            <NumberField label={item.name} value={item.score} onSave={(v) => onRate(i, v)} />
          </li>
        ))}
      </ul>
    </div>
  );
}

function Table({ head, children }: { head: string[]; children: React.ReactNode }) {
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-sm">
        <thead>
          <tr className="border-b text-left text-xs text-muted-foreground">
            {head.map((h) => (
              <th key={h} className="p-2 font-medium">
                {h}
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="divide-y">{children}</tbody>
      </table>
    </div>
  );
}

/** Saves when you leave the field or press Enter, not on every keystroke. */
function NumberField({
  label,
  value,
  min = 1,
  max = 10,
  step = 1,
  wide,
  onSave,
}: {
  label: string;
  value: number;
  min?: number;
  max?: number;
  step?: number | "any";
  wide?: boolean;
  onSave: (value: number) => void;
}) {
  return (
    <Input
      key={value}
      type="number"
      aria-label={label}
      defaultValue={value}
      min={min}
      max={max}
      step={step}
      onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
      onBlur={(e) => {
        const next = Math.min(max, Math.max(min, e.target.valueAsNumber));
        if (Number.isNaN(next)) e.target.value = String(value);
        else if (next !== value) onSave(next);
      }}
      className={cn("h-7 px-2 text-sm", wide ? "w-full" : "w-16 shrink-0")}
    />
  );
}

const money = (n: number) =>
  new Intl.NumberFormat("en-US", {
    style: "currency",
    currency: "USD",
    notation: "compact",
    maximumSignificantDigits: 3,
  }).format(n);

const percent = (n: number) =>
  Number.isFinite(n)
    ? new Intl.NumberFormat("en-US", { style: "percent", maximumSignificantDigits: 2 }).format(n)
    : "0%";
