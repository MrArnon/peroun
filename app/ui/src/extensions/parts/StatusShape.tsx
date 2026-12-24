import type { ReactNode } from "react";

export type StatusKind = "ok" | "off" | "problem" | "attention" | "busy" | "managed" | "unknown";

const STROKE = {
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.75,
  strokeLinecap: "round",
} as const;

const SHAPES: Record<StatusKind, ReactNode> = {
  ok: <circle cx="8" cy="8" r="5" fill="currentColor" />,
  off: <circle cx="8" cy="8" r="4.5" {...STROKE} />,
  problem: <path d="M4 4l8 8M12 4l-8 8" {...STROKE} strokeWidth={2} />,
  attention: <path d="M8 2.5l6 11H2z" fill="currentColor" />,
  busy: <path className="ext-spin" d="M8 3a5 5 0 1 1-5 5" {...STROKE} />,
  managed: <rect x="3.5" y="3.5" width="9" height="9" rx="1" fill="currentColor" />,
  unknown: (
    <>
      <path d="M6 6a2 2 0 1 1 3 1.7c-.7.4-1 .8-1 1.6" {...STROKE} />
      <circle cx="8" cy="12.2" r="1" fill="currentColor" />
    </>
  ),
};

type Props = { kind: StatusKind; text: string; showText?: boolean };

export function StatusShape({ kind, text, showText = true }: Props) {
  return (
    <span className="ext-status" data-kind={kind}>
      <svg
        width="12"
        height="12"
        viewBox="0 0 16 16"
        aria-hidden="true"
        className="ext-status-shape"
      >
        {SHAPES[kind]}
      </svg>
      <span className={showText ? "ext-status-text" : "visually-hidden"}>{text}</span>
    </span>
  );
}
