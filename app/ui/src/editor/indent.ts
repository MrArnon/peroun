const STEPS = [4, 2, 8];

// Tabs when most indented lines start with one; else the commonest step of 2, 4 or 8 spaces.
export function guessIndent(text: string): string {
  let tabs = 0;
  let spaces = 0;
  let previous = -1;
  const counts = new Map<number, number>();
  let seen = 0;
  for (const line of text.split("\n")) {
    if (seen >= 1_000) break;
    const lead = /^[ \t]*/.exec(line)?.[0] ?? "";
    if (lead.length === line.replace(/\r$/, "").length) continue;
    if (!lead) {
      previous = 0;
      continue;
    }
    seen++;
    if (lead[0] === "\t") tabs++;
    else spaces++;
    const width = lead.replace(/\t/g, "    ").length;
    if (previous >= 0) {
      const step = Math.abs(width - previous);
      if (STEPS.includes(step)) counts.set(step, (counts.get(step) ?? 0) + 1);
    }
    previous = width;
  }
  if (tabs > spaces) return "\t";
  let best = 4;
  let most = 0;
  for (const step of STEPS) {
    const n = counts.get(step) ?? 0;
    if (n > most) {
      best = step;
      most = n;
    }
  }
  return " ".repeat(best);
}
