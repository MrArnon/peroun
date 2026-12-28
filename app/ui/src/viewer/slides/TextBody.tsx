import type { CSSProperties } from "react";
import type { SlideRun, SlideText } from "../../api";

const COLOUR = /^#[0-9a-f]{6}$/;
const FONT = /^[\p{L}\p{N} ._-]{1,64}$/u;
const EMU_PER_POINT = 12_700;
const ALIGN = { left: "left", center: "center", right: "right", justify: "justify" } as const;
const ANCHOR = { top: "flex-start", middle: "center", bottom: "flex-end" } as const;

export const colour = (value: unknown): string | undefined =>
  typeof value === "string" && COLOUR.test(value) ? value : undefined;

export const num = (value: unknown): number =>
  typeof value === "number" && Number.isFinite(value) ? value : 0;

const family = (font: string | null) =>
  font && FONT.test(font) ? `"${font}", sans-serif` : "sans-serif";

function runStyle(run: SlideRun, k: number): CSSProperties {
  return {
    fontSize: num(run.size ?? 18) * EMU_PER_POINT * k,
    fontWeight: run.bold ? 700 : undefined,
    fontStyle: run.italic ? "italic" : undefined,
    textDecoration: run.underline ? "underline" : undefined,
    color: colour(run.colour),
    fontFamily: family(run.font),
  };
}

type Props = { text: SlideText; k: number; cell?: boolean };

// `k` is pixels per EMU; a cell's body flows in its table cell instead of filling the shape.
export function TextBody({ text, k, cell }: Props) {
  const [l, t, r, b] = text.insets.map((v) => num(v) * k);
  const scale = num(text.fontScale) > 0 ? k * text.fontScale : k;
  return (
    <div
      className={cell ? "slide-cell-text" : "slide-text-body"}
      style={{ padding: `${t}px ${r}px ${b}px ${l}px`, justifyContent: ANCHOR[text.anchor] }}
    >
      {text.paragraphs.map((p, i) => {
        const first = p.runs[0];
        return (
          <p
            // biome-ignore lint/suspicious/noArrayIndexKey: paragraphs have no identity of their own
            key={i}
            className="slide-para"
            style={{ textAlign: ALIGN[p.align], marginLeft: num(p.indent) * k || undefined }}
          >
            {p.bullet && (
              <span
                style={
                  first && {
                    fontSize: runStyle(first, scale).fontSize,
                    color: colour(first.colour),
                    fontFamily: family(first.font),
                  }
                }
              >
                {`${p.bullet} `}
              </span>
            )}
            {p.runs.map((run, j) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: runs have no identity of their own
              <span key={j} style={runStyle(run, scale)}>
                {run.text}
              </span>
            ))}
          </p>
        );
      })}
    </div>
  );
}
