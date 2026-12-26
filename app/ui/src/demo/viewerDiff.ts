import type { DiffLine, FileDiff, Hunk } from "../api";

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

function hunkOf(lines: DiffLine[]): Hunk {
  const first = lines[0];
  const olds = lines.filter((l) => l.op !== "+");
  const news = lines.filter((l) => l.op !== "-");
  const oldStart = olds[0]?.oldNo ?? (first.newNo ?? 1) - 1;
  const newStart = news[0]?.newNo ?? (first.oldNo ?? 1) - 1;
  return {
    oldStart,
    oldLines: olds.length,
    newStart,
    newLines: news.length,
    header: `@@ -${oldStart},${olds.length} +${newStart},${news.length} @@`,
    lines,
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
