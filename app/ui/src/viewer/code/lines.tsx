import { Fragment, type ReactNode } from "react";
import { visibleText } from "../../changes/visible";
import type { Marked } from "../../changes/wordPairs";
import type { WordPart } from "../../chat/wordDiff";
import { TokenRuns } from "../tokens/CodeBlock";
import type { Token } from "../tokens/tokenize";
import { ChangeGutter, type GutterKind } from "./changes/Gutter";

export type LineMark = { start: number; end: number; current: boolean; change?: boolean };

/** Word marks of a changed line as offsets, or none when they do not spell the line. */
export function changeMarks(parts: WordPart[] | undefined, text: string): LineMark[] {
  if (!parts || parts.map((p) => p.text).join("") !== text) return [];
  const out: LineMark[] = [];
  let at = 0;
  for (const p of parts) {
    if (p.kind !== "same")
      out.push({ start: at, end: at + p.text.length, current: false, change: true });
    at += p.text.length;
  }
  return out;
}

export function MarkedText({ line }: { line: Marked }) {
  if (!line.parts) return <>{visibleText(line.text)}</>;
  return (
    <>
      {line.parts.map((p, j) =>
        p.kind === "same" ? (
          // biome-ignore lint/suspicious/noArrayIndexKey: parts are static per line
          <Fragment key={j}>{visibleText(p.text)}</Fragment>
        ) : (
          // biome-ignore lint/suspicious/noArrayIndexKey: parts are static per line
          <mark key={j} data-change={p.kind}>
            {visibleText(p.text)}
          </mark>
        ),
      )}
    </>
  );
}

function slice(tokens: Token[], from: number, to: number): Token[] {
  const out: Token[] = [];
  let at = 0;
  for (const token of tokens) {
    const start = at;
    at += token.text.length;
    if (at <= from || start >= to) continue;
    out.push({ text: token.text.slice(Math.max(from - start, 0), to - start), type: token.type });
  }
  return out;
}

export function LineText({ tokens, marks }: { tokens: Token[]; marks: LineMark[] }) {
  if (marks.length === 0) return <TokenRuns tokens={tokens} />;
  const length = tokens.reduce((n, t) => n + t.text.length, 0);
  const out: ReactNode[] = [];
  let at = 0;
  for (const mark of marks) {
    if (mark.start > at)
      out.push(<TokenRuns key={`t${at}`} tokens={slice(tokens, at, mark.start)} />);
    const inner = <TokenRuns tokens={slice(tokens, mark.start, mark.end)} />;
    out.push(
      mark.change ? (
        <mark key={`m${mark.start}`} data-change="add">
          {inner}
        </mark>
      ) : (
        <mark key={`m${mark.start}`} data-find="" data-current={mark.current ? "" : undefined}>
          {inner}
        </mark>
      ),
    );
    at = mark.end;
  }
  if (at < length) out.push(<TokenRuns key={`t${at}`} tokens={slice(tokens, at, length)} />);
  return <>{out}</>;
}

export type LineChange = { kind: GutterKind; deletion: boolean; folded: boolean };

type RowProps = {
  number: number;
  tokens: Token[];
  marks: LineMark[];
  target: boolean;
  change?: LineChange;
};

export function LineRow({ number, tokens, marks, target, change }: RowProps) {
  const tint = change?.kind ? " diff-add" : "";
  return (
    <div className={`code-line${tint}${target ? " line-target" : ""}`}>
      <span className="code-gutter" aria-hidden="true">
        {number}
      </span>
      {change ? <ChangeGutter {...change} /> : null}
      <span className="code-text">
        <LineText tokens={tokens} marks={marks} />
      </span>
    </div>
  );
}

export function RemovedRow({ line }: { line: Marked }) {
  return (
    <div className="code-line diff-del">
      <span className="code-gutter code-gutter-old" aria-hidden="true">
        {line.oldNo}
      </span>
      <ChangeGutter kind="removed" deletion={false} folded={false} />
      <span className="code-text">
        <MarkedText line={line} />
      </span>
    </div>
  );
}

/** The place after the last line, for removals at the end of the file. */
export function EndRow({ folded }: { folded: boolean }) {
  return (
    <div className="code-line code-end">
      <span className="code-gutter" aria-hidden="true" />
      <ChangeGutter kind={null} deletion folded={folded} />
    </div>
  );
}
