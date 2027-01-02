export type NeedYouEntry = { key: string; kind: "needsYou" | "finished"; since: number };

const KEEP_MS = 5_000;

let order: string[] = [];
let pos = -1;
let last = Number.NEGATIVE_INFINITY;

const fresh = (entries: NeedYouEntry[]) =>
  [...entries]
    .sort((a, b) => (a.kind === b.kind ? a.since - b.since : a.kind === "needsYou" ? -1 : 1))
    .map((e) => e.key);

/** The session the next press opens, or null when none waits. */
export function cycle(dir: 1 | -1, entries: NeedYouEntry[], now: number): string | null {
  const live = new Set(entries.map((e) => e.key));
  if (now - last > KEEP_MS || !order.some((k) => live.has(k))) {
    order = fresh(entries);
    pos = dir === 1 ? -1 : 0;
  }
  const n = order.length;
  for (let i = 1; i <= n; i++) {
    const p = (((pos + dir * i) % n) + n) % n;
    if (live.has(order[p])) {
      pos = p;
      last = now;
      return order[p];
    }
  }
  resetCycle();
  return null;
}

export function resetCycle(): void {
  order = [];
  pos = -1;
  last = Number.NEGATIVE_INFINITY;
}
