/** Score bands from the product spec. The word always goes with the colour. */
export function scoreBand(score: number): { label: string; text: string; bar: string } {
  if (score >= 80)
    return { label: "Strong fit", text: "text-green-700 dark:text-green-400", bar: "bg-green-600" };
  if (score >= 60)
    return { label: "Moderate fit", text: "text-lime-700 dark:text-lime-400", bar: "bg-lime-600" };
  if (score >= 40)
    return { label: "Weak fit", text: "text-amber-700 dark:text-amber-400", bar: "bg-amber-500" };
  return { label: "Poor fit", text: "text-red-700 dark:text-red-400", bar: "bg-red-600" };
}
