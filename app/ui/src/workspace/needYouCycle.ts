export type NeedYouEntry = { key: string; kind: "needsYou" | "finished"; since: number };

/** The session the next press opens, or null when none waits. */
export function cycle(_dir: 1 | -1, entries: NeedYouEntry[], _now: number): string | null {
  return entries.find((e) => e.kind === "needsYou")?.key ?? null;
}

export function resetCycle(): void {}
