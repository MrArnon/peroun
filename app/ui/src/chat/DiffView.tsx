import { useMemo } from "react";
import { FileLink } from "./FileLink";
import { tokenCount, type WordPart, wordDiff } from "./wordDiff";

type Line = { op: " " | "-" | "+"; text: string };

const MAX_LINES = 400;
const MAX_RENDERED = 2000;
const WORD_CELL_BUDGET = 1_000_000;
const MIN_SHARED = 0.4;
const WORD_CHAR = /[\p{L}\p{N}_]/u;

export function diffLines(oldText: string, newText: string): Line[] {
  const a = oldText === "" ? [] : oldText.split(/\r?\n/);
  const b = newText === "" ? [] : newText.split(/\r?\n/);
  if (a.length > MAX_LINES || b.length > MAX_LINES) {
    return [
      ...a.map((text) => ({ op: "-" as const, text })),
      ...b.map((text) => ({ op: "+" as const, text })),
    ];
  }
  const lcs: number[][] = Array.from({ length: a.length + 1 }, () =>
    new Array(b.length + 1).fill(0),
  );
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      lcs[i][j] = a[i] === b[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);
    }
  }
  const out: Line[] = [];
  let i = 0;
  let j = 0;
  while (i < a.length && j < b.length) {
    if (a[i] === b[j]) {
      out.push({ op: " ", text: a[i] });
      i++;
      j++;
    } else if (lcs[i + 1][j] >= lcs[i][j + 1]) {
      out.push({ op: "-", text: a[i++] });
    } else {
      out.push({ op: "+", text: b[j++] });
    }
  }
  while (i < a.length) out.push({ op: "-", text: a[i++] });
  while (j < b.length) out.push({ op: "+", text: b[j++] });
  return out;
}

export function DiffView({
  oldText,
  newText,
  path,
  epoch,
  lineNumbers = false,
}: {
  oldText: string;
  newText: string;
  path?: string;
  /** Changes when the file may have appeared, so the header link resolves again. */
  epoch?: string;
  /** Only when `newText` is the whole file; an edit's snippet does not start at line 1. */
  lineNumbers?: boolean;
}) {
  const { lines, hidden } = useMemo(() => {
    const all = diffLines(oldText, newText);
    const shown = all.slice(0, MAX_RENDERED);
    return { lines: numbered(withWords(shown)), hidden: all.length - shown.length };
  }, [oldText, newText]);
  return (
    <figure aria-label="Diff" className={lineNumbers ? "diff" : "diff diff-plain"}>
      {path && (
        <figcaption className="diff-path">
          <FileLink text={path} epoch={epoch} />
        </figcaption>
      )}
      {lines.map((l) => (
        <div
          key={l.id}
          data-kind={l.op === "+" ? "add" : l.op === "-" ? "del" : "same"}
          className={`diff-line diff-${l.op === "+" ? "add" : l.op === "-" ? "del" : "ctx"}`}
        >
          {lineNumbers && (
            <span className="diff-gutter" aria-hidden="true">
              {l.newNo ?? ""}
            </span>
          )}
          {l.op === " " ? "  " : `${l.op} `}
          {l.parts
            ? l.parts.map((p, i) =>
                p.kind === "same" ? (
                  p.text
                ) : (
                  // biome-ignore lint/suspicious/noArrayIndexKey: parts are static per render
                  <mark key={i} data-change={p.kind}>
                    {p.text}
                  </mark>
                ),
              )
            : l.text}
        </div>
      ))}
      {hidden > 0 && <div className="diff-line">{`… ${hidden} more lines`}</div>}
    </figure>
  );
}

type WLine = Line & { parts?: WordPart[] };

type Numbered = WLine & { id: number; newNo: number | null };

function numbered(lines: WLine[]): Numbered[] {
  let b = 0;
  return lines.map((l, id) => ({ ...l, id, newNo: l.op === "-" ? null : ++b }));
}

function withWords(lines: Line[]): WLine[] {
  const out: WLine[] = lines.map((l) => ({ ...l }));
  let cells = 0;
  let i = 0;
  while (i < out.length) {
    if (out[i].op !== "-") {
      i++;
      continue;
    }
    let d = i;
    while (d < out.length && out[d].op === "-") d++;
    let a = d;
    while (a < out.length && out[a].op === "+") a++;
    const n = Math.min(d - i, a - d);
    for (let k = 0; k < n; k++) {
      const before = out[i + k].text;
      const after = out[d + k].text;
      cells += tokenCount(before) * tokenCount(after);
      if (cells > WORD_CELL_BUDGET) return out;
      const parts = wordDiff(before, after);
      if (!related(parts)) continue;
      out[i + k].parts = side(parts, "add");
      out[d + k].parts = side(parts, "del");
    }
    i = Math.max(a, d);
  }
  return out;
}

function side(parts: WordPart[], drop: "add" | "del"): WordPart[] {
  const out: WordPart[] = [];
  for (const p of parts) {
    if (p.kind === drop) continue;
    const last = out[out.length - 1];
    if (last && last.kind === p.kind) last.text += p.text;
    else out.push({ ...p });
  }
  return out;
}

function related(parts: WordPart[]): boolean {
  let shared = 0;
  let before = 0;
  let after = 0;
  for (const p of parts) {
    if (!WORD_CHAR.test(p.text)) continue;
    const n = p.text.length;
    if (p.kind === "same") shared += n;
    if (p.kind !== "add") before += n;
    if (p.kind !== "del") after += n;
  }
  return shared > 0 && shared >= MIN_SHARED * Math.min(before, after);
}
