import type { Change, DiffLine, FileDiff, Hunk } from "../api";

const linesOf = (text: string) => (text === "" ? [] : text.replace(/\n$/, "").split("\n"));

// A longest-common-subsequence walk, as git's own diff would pair these short texts.
function walk(a: string[], b: string[]): DiffLine[] {
  const n = a.length;
  const m = b.length;
  const lcs = Array.from({ length: n + 1 }, () => new Array<number>(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i--)
    for (let j = m - 1; j >= 0; j--)
      lcs[i][j] = a[i] === b[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);
  const out: DiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < n || j < m) {
    if (i < n && j < m && a[i] === b[j]) {
      out.push({ op: " ", text: a[i], oldNo: i + 1, newNo: j + 1 });
      i++;
      j++;
    } else if (i < n && (j >= m || lcs[i + 1][j] >= lcs[i][j + 1])) {
      out.push({ op: "-", text: a[i], oldNo: i + 1, newNo: null });
      i++;
    } else {
      out.push({ op: "+", text: b[j], oldNo: null, newNo: j + 1 });
      j++;
    }
  }
  return out;
}

// A stand-in for the core's SHA-256: stable for the same old line and run text.
function fingerprint(oldStart: number, run: DiffLine[]): string {
  let h = 2166136261;
  for (const c of `${oldStart}\n${run.map((l) => l.op + l.text).join("\n")}`)
    h = Math.imul(h ^ c.charCodeAt(0), 16777619) >>> 0;
  return `demo${oldStart.toString(16).padStart(4, "0")}${h.toString(16).padStart(8, "0")}`;
}

// Each run of removed then added lines, as the core sends them.
function changesOf(lines: DiffLine[]): Change[] {
  const out: Change[] = [];
  let lastOld = (lines[0]?.oldNo ?? 1) - 1;
  let lastNew = (lines[0]?.newNo ?? 1) - 1;
  let i = 0;
  while (i < lines.length) {
    const l = lines[i];
    if (l.op === " ") {
      lastOld = l.oldNo ?? lastOld;
      lastNew = l.newNo ?? lastNew;
      i++;
      continue;
    }
    const start = i;
    while (i < lines.length && lines[i].op === "-") i++;
    const mid = i;
    while (i < lines.length && lines[i].op === "+") i++;
    const run = lines.slice(start, i);
    const oldStart = mid > start ? (lines[start].oldNo ?? 0) : lastOld;
    const newStart = i > mid ? (lines[mid].newNo ?? 0) : lastNew;
    out.push({
      index: start,
      oldStart,
      newStart,
      removed: mid - start,
      added: i - mid,
      fingerprint: fingerprint(oldStart, run),
    });
    for (const x of run) {
      lastOld = x.oldNo ?? lastOld;
      lastNew = x.newNo ?? lastNew;
    }
  }
  return out;
}

function hunkOf(lines: DiffLine[]): Hunk {
  const first = lines[0];
  const olds = lines.filter((l) => l.op !== "+");
  const news = lines.filter((l) => l.op !== "-");
  const oldStart = olds[0]?.oldNo ?? (first.newNo ?? 1) - 1;
  const newStart = news[0]?.newNo ?? (first.oldNo ?? 1) - 1;
  return {
    id: "0000000000000000",
    oldStart,
    oldLines: olds.length,
    newStart,
    newLines: news.length,
    header: `@@ -${oldStart},${olds.length} +${newStart},${news.length} @@`,
    lines,
    changes: changesOf(lines),
  };
}

/** The diff of `path` from `head` to `now`, with `context` unchanged lines around each change. */
export function diffOf(path: string, head: string, now: string, context: number): FileDiff {
  const all = walk(linesOf(head), linesOf(now));
  const keep = all.map((_, k) => all.some((l, c) => l.op !== " " && Math.abs(c - k) <= context));
  const hunks: Hunk[] = [];
  let run: DiffLine[] = [];
  all.forEach((l, k) => {
    if (keep[k]) run.push(l);
    else if (run.length) {
      hunks.push(hunkOf(run));
      run = [];
    }
  });
  if (run.length) hunks.push(hunkOf(run));
  return { path, status: "modified", binary: false, tooLarge: false, hunks };
}

/** `now` with the change of `print` put back as it was in `head`; null when no change has it. */
export function revertChange(head: string, now: string, print: string): string | null {
  const lines = walk(linesOf(head), linesOf(now));
  const at = changesOf(lines).findIndex((c) => c.fingerprint === print);
  if (at < 0) return null;
  const out: string[] = [];
  let run = -1;
  let k = 0;
  while (k < lines.length) {
    const l = lines[k];
    if (l.op === " ") {
      out.push(l.text);
      k++;
      continue;
    }
    run++;
    const start = k;
    while (k < lines.length && lines[k].op === "-") k++;
    const mid = k;
    while (k < lines.length && lines[k].op === "+") k++;
    const keep = run === at ? lines.slice(start, mid) : lines.slice(mid, k);
    for (const x of keep) out.push(x.text);
  }
  return out.length ? `${out.join("\n")}\n` : "";
}
