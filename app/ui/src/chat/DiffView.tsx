type Line = { op: " " | "-" | "+"; text: string };

const MAX_LINES = 400;
const MAX_RENDERED = 2000;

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
}: {
  oldText: string;
  newText: string;
  path?: string;
}) {
  const all = diffLines(oldText, newText);
  const lines = all.slice(0, MAX_RENDERED);
  const hidden = all.length - lines.length;
  return (
    <figure aria-label="Diff" className="diff">
      {path && <figcaption className="diff-path">{path}</figcaption>}
      {numbered(lines).map((l) => (
        <div
          key={l.id}
          className={`diff-line diff-${l.op === "+" ? "add" : l.op === "-" ? "del" : "ctx"}`}
        >
          <span className="diff-gutter" aria-hidden="true">
            {l.oldNo ?? ""}
          </span>
          <span className="diff-gutter" aria-hidden="true">
            {l.newNo ?? ""}
          </span>
          {l.op === " " ? `  ${l.text}` : `${l.op} ${l.text}`}
        </div>
      ))}
      {hidden > 0 && <div className="diff-line">{`… ${hidden} more lines`}</div>}
    </figure>
  );
}

type Numbered = Line & { id: number; oldNo: number | null; newNo: number | null };

function numbered(lines: Line[]): Numbered[] {
  let a = 0;
  let b = 0;
  return lines.map((l, id) => ({
    ...l,
    id,
    oldNo: l.op === "+" ? null : ++a,
    newNo: l.op === "-" ? null : ++b,
  }));
}
