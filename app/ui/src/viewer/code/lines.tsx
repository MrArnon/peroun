import type { ReactNode } from "react";
import { TokenRuns } from "../tokens/CodeBlock";
import type { Token } from "../tokens/tokenize";

export type LineMark = { start: number; end: number; current: boolean };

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
    out.push(
      <mark key={`m${mark.start}`} data-find="" data-current={mark.current ? "" : undefined}>
        <TokenRuns tokens={slice(tokens, mark.start, mark.end)} />
      </mark>,
    );
    at = mark.end;
  }
  if (at < length) out.push(<TokenRuns key={`t${at}`} tokens={slice(tokens, at, length)} />);
  return <>{out}</>;
}

type RowProps = {
  number: number;
  tokens: Token[];
  marks: LineMark[];
  target: boolean;
};

export function LineRow({ number, tokens, marks, target }: RowProps) {
  return (
    <div className={target ? "code-line line-target" : "code-line"}>
      <span className="code-gutter" aria-hidden="true">
        {number}
      </span>
      <span className="code-text">
        <LineText tokens={tokens} marks={marks} />
      </span>
    </div>
  );
}
