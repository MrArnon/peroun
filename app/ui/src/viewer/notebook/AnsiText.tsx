import { Fragment } from "react";
import type { AnsiSpan } from "../../api";

function classes(span: AnsiSpan): string | undefined {
  const out: string[] = [];
  if (span.fg !== null) out.push(`ansi-fg-${span.fg}`);
  if (span.bg !== null) out.push(`ansi-bg-${span.bg}`);
  if (span.bold) out.push("ansi-bold");
  if (span.italic) out.push("ansi-italic");
  if (span.underline) out.push("ansi-underline");
  return out.length > 0 ? out.join(" ") : undefined;
}

export function AnsiText({ spans }: { spans: AnsiSpan[] }) {
  return spans.map((span, i) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: spans have no identity of their own
    <span key={i} className={classes(span)}>
      {span.text}
    </span>
  ));
}

export function AnsiLines({ lines }: { lines: AnsiSpan[][] }) {
  return lines.map((line, i) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: lines have no identity of their own
    <Fragment key={i}>
      {i > 0 && "\n"}
      <span className="nb-line">
        <AnsiText spans={line} />
      </span>
    </Fragment>
  ));
}
