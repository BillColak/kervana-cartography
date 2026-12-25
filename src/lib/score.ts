import frameworks from "@/data/frameworks.json";

/** Frameworks that count towards the fit score. The 24 Steps join once they are all accepted. */
export const SCORED_COUNT = frameworks.filter((f) => f.weight > 0).length + 1;

/** With fewer frameworks than this a score says too little to call it strong or weak. */
const ENOUGH = 5;

const TOO_EARLY = { label: "Too early to tell", text: "", bar: "bg-muted-foreground" };

/** Score bands from the product spec. The word always goes with the colour. */
export function scoreBand(
  score: number,
  basis: number,
): { label: string; text: string; bar: string } {
  if (basis < ENOUGH) return TOO_EARLY;
  if (score >= 80)
    return { label: "Strong fit", text: "text-green-700 dark:text-green-400", bar: "bg-green-600" };
  if (score >= 60)
    return { label: "Moderate fit", text: "text-lime-700 dark:text-lime-400", bar: "bg-lime-600" };
  if (score >= 40)
    return { label: "Weak fit", text: "text-amber-700 dark:text-amber-400", bar: "bg-amber-500" };
  return { label: "Poor fit", text: "text-red-700 dark:text-red-400", bar: "bg-red-600" };
}
