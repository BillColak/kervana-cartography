import { useState } from "react";

/**
 * Hand-drawn SVG, so no chart library is needed. The numbers are always listed next to the chart too.
 * The two series colours were checked for colour-blind separation on both themes.
 */
const YOU = "text-violet-600 dark:text-violet-500";
const INDUSTRY = "text-teal-600";
const SURFACE = "stroke-background";

export function RadarChart({ items }: { items: { name: string; score: number }[] }) {
  const size = 280;
  const radius = 84;
  const at = (i: number, value: number) => {
    const angle = (i / items.length) * 2 * Math.PI - Math.PI / 2;
    const r = (value / 10) * radius;
    return [size / 2 + r * Math.cos(angle), size / 2 + r * Math.sin(angle)];
  };
  const ring = (value: number) => items.map((_, i) => at(i, value).join(",")).join(" ");

  return (
    <svg
      viewBox={`0 0 ${size} ${size}`}
      className="w-full max-w-xs overflow-visible px-6"
      role="img"
      aria-label="Radar chart of the forces"
    >
      {[2.5, 5, 7.5, 10].map((v) => (
        <polygon key={v} points={ring(v)} className="fill-none stroke-border" />
      ))}
      <g className={YOU}>
        <polygon
          points={items.map((item, i) => at(i, item.score).join(",")).join(" ")}
          fill="currentColor"
          fillOpacity={0.15}
          stroke="currentColor"
          strokeWidth={2}
          strokeLinejoin="round"
        />
        {items.map((item, i) => {
          const [x, y] = at(i, item.score);
          return (
            <g key={item.name}>
              <circle cx={x} cy={y} r={4} fill="currentColor" className={SURFACE} strokeWidth={2} />
              <circle cx={x} cy={y} r={14} fill="transparent">
                <title>{`${item.name}: ${item.score}/10`}</title>
              </circle>
            </g>
          );
        })}
      </g>
      {items.map((item, i) => {
        const [x, y] = at(i, 12.4);
        const side = x - size / 2;
        return (
          <text
            key={item.name}
            x={x}
            y={y}
            textAnchor={side > 8 ? "start" : side < -8 ? "end" : "middle"}
            dominantBaseline="middle"
            // Side labels sit on top of their corner so the longer ones stay inside the frame.
            dx={side > 8 ? -26 : side < -8 ? 26 : 0}
            dy={Math.abs(side) > 8 ? (y < size / 2 ? -12 : 10) : 0}
            className="fill-muted-foreground text-[11px]"
          >
            {item.name}
          </text>
        );
      })}
    </svg>
  );
}

/** Blue Ocean's strategy canvas: what rivals offer against what you would. */
export function StrategyCanvas({
  factors,
}: { factors: { name: string; industry: number; you: number }[] }) {
  const [hover, setHover] = useState<number | null>(null);
  const width = 640;
  const height = 270;
  const box = { left: 28, right: 20, top: 12, bottom: 62 };
  const step = (width - box.left - box.right) / Math.max(factors.length, 1);
  const x = (i: number) => box.left + step * (i + 0.5);
  const y = (v: number) => box.top + (1 - v / 10) * (height - box.top - box.bottom);
  const line = (key: "you" | "industry") => factors.map((f, i) => `${x(i)},${y(f[key])}`).join(" ");
  const shown = hover === null ? null : factors[hover];

  return (
    <div>
      <div className="flex gap-4 text-xs text-muted-foreground mb-1">
        <LegendItem className={YOU}>You</LegendItem>
        <LegendItem className={INDUSTRY}>Industry today</LegendItem>
        <span className="ml-auto text-foreground" aria-live="polite">
          {shown && `${shown.name}: you ${shown.you}, industry ${shown.industry}`}
        </span>
      </div>
      <svg
        viewBox={`0 0 ${width} ${height}`}
        className="w-full"
        role="img"
        aria-label="Strategy canvas: you against the industry"
      >
        {[0, 5, 10].map((v) => (
          <g key={v}>
            <line
              x1={box.left}
              x2={width - box.right}
              y1={y(v)}
              y2={y(v)}
              className="stroke-border"
            />
            <text
              x={box.left - 8}
              y={y(v)}
              textAnchor="end"
              dominantBaseline="middle"
              className="fill-muted-foreground text-[11px]"
            >
              {v}
            </text>
          </g>
        ))}
        {hover !== null && (
          <line
            x1={x(hover)}
            x2={x(hover)}
            y1={box.top}
            y2={y(0)}
            className="stroke-muted-foreground"
            strokeDasharray="3 3"
          />
        )}
        {(["industry", "you"] as const).map((key) => (
          <g key={key} className={key === "you" ? YOU : INDUSTRY}>
            <polyline
              points={line(key)}
              fill="none"
              stroke="currentColor"
              strokeWidth={2}
              strokeLinejoin="round"
            />
            {factors.map((f, i) => (
              <circle
                key={f.name}
                cx={x(i)}
                cy={y(f[key])}
                r={4.5}
                fill="currentColor"
                className={SURFACE}
                strokeWidth={2}
              />
            ))}
          </g>
        ))}
        {factors.map((f, i) => (
          <foreignObject
            key={f.name}
            x={x(i) - step / 2 + 2}
            y={y(0) + 8}
            width={step - 4}
            height={50}
          >
            <div className="text-[11px] leading-tight text-center text-muted-foreground line-clamp-3">
              {f.name}
            </div>
          </foreignObject>
        ))}
        {factors.map((f, i) => (
          <rect
            key={f.name}
            x={x(i) - step / 2}
            y={0}
            width={step}
            height={height}
            fill="transparent"
            onPointerEnter={() => setHover(i)}
            onPointerLeave={() => setHover(null)}
          />
        ))}
      </svg>
    </div>
  );
}

function LegendItem({ className, children }: { className: string; children: React.ReactNode }) {
  return (
    <span className="flex items-center gap-1.5">
      <svg width="16" height="8" className={className} aria-hidden="true">
        <line x1="0" x2="16" y1="4" y2="4" stroke="currentColor" strokeWidth="2" />
      </svg>
      {children}
    </span>
  );
}

/** Growth against share. Share is read on a square-root scale, because newcomers all sit near zero. */
export function BcgMatrix({ growth, share }: { growth: number; share: number }) {
  const left = Math.sqrt(Math.min(Math.max(share, 0), 1)) * 100;
  const bottom = (Math.min(Math.max(growth, 0), 20) / 20) * 100;
  const quadrant =
    growth >= 10 ? (left >= 50 ? "Star" : "Question mark") : left >= 50 ? "Cash cow" : "Dog";
  const cell = (name: string) => (
    <div
      className={`p-2 text-xs ${name === quadrant ? "font-semibold bg-muted" : "text-muted-foreground"}`}
    >
      {name}
    </div>
  );
  return (
    <figure className="w-full max-w-xs">
      <div className="relative">
        <div className="grid h-56 grid-cols-2 grid-rows-2 divide-x divide-y rounded-md border">
          {cell("Question mark")}
          {cell("Star")}
          {cell("Dog")}
          {cell("Cash cow")}
        </div>
        <div
          role="img"
          aria-label={`${quadrant}: ${growth}% growth, relative share ${share}`}
          title={`${quadrant}: ${growth}% growth, relative share ${share}`}
          className="absolute h-4 w-4 -translate-x-1/2 translate-y-1/2 rounded-full bg-violet-600 dark:bg-violet-500 ring-2 ring-background"
          style={{
            left: `${Math.min(Math.max(left, 4), 96)}%`,
            bottom: `${Math.min(Math.max(bottom, 4), 96)}%`,
          }}
        />
      </div>
      <figcaption className="mt-1 text-xs text-muted-foreground">
        Up: market growth (0-20% a year). Right: your share against the biggest rival.
      </figcaption>
    </figure>
  );
}

export function Meter({ value, max = 10, label }: { value: number; max?: number; label: string }) {
  return (
    <div
      className="h-2 w-full rounded bg-muted"
      role="img"
      aria-label={`${label}: ${value} of ${max}`}
      title={`${label}: ${value}/${max}`}
    >
      <div
        className="h-full rounded-r bg-violet-600 dark:bg-violet-500"
        style={{ width: `${Math.min(100, (value / max) * 100)}%` }}
      />
    </div>
  );
}
