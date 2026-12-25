import type { ReactNode } from "react";

export type GlyphName =
  | "paperclip"
  | "image"
  | "at"
  | "rewind"
  | "fork"
  | "queue"
  | "pin"
  | "archive"
  | "tasks"
  | "diff"
  | "unread";

const PATHS: Record<GlyphName, ReactNode> = {
  paperclip: (
    <path d="M13 7.5 8 12.5a3 3 0 0 1-4.5-4.2L9 2.8a2 2 0 0 1 2.9 2.8L6.6 11a1 1 0 0 1-1.5-1.4L10 4.8" />
  ),
  image: (
    <>
      <rect x="1.5" y="2.5" width="13" height="11" rx="1.5" />
      <circle cx="5.5" cy="6" r="1.2" />
      <path d="m2 12 4-4 3 3 2-2 3.5 3.5" />
    </>
  ),
  at: (
    <>
      <circle cx="8" cy="8" r="2.5" />
      <path d="M10.5 8v1a2 2 0 0 0 4 0V8a6.5 6.5 0 1 0-2.6 5.2" />
    </>
  ),
  rewind: (
    <>
      <path d="M2.5 3v3.5H6" />
      <path d="M2.8 6.5A5.5 5.5 0 1 1 3.5 11" />
      <path d="M8 5v3l2 1.5" />
    </>
  ),
  fork: (
    <>
      <circle cx="4" cy="3" r="1.5" />
      <circle cx="12" cy="3" r="1.5" />
      <circle cx="8" cy="13" r="1.5" />
      <path d="M4 4.5v1.5a2 2 0 0 0 2 2h4a2 2 0 0 0 2-2V4.5M8 8v3.5" />
    </>
  ),
  queue: <path d="M2.5 4h11M2.5 8h7M2.5 12h7M12 10v4M10 12h4" />,
  pin: (
    <>
      <path d="M6 2h4l-.5 4 2.5 2.5H4L6.5 6z" />
      <path d="M8 8.5V14" />
    </>
  ),
  archive: (
    <>
      <rect x="1.5" y="2.5" width="13" height="3" rx="1" />
      <path d="M2.5 5.5v7a1 1 0 0 0 1 1h9a1 1 0 0 0 1-1v-7M6.5 8.5h3" />
    </>
  ),
  tasks: <path d="M2 4l1 1 2-2M2 8.5l1 1 2-2M2 13l1 1 2-2M7.5 4h6.5M7.5 8.5h6.5M7.5 13h6.5" />,
  diff: (
    <>
      <path d="M4.5 2v6M1.5 5h6M1.5 11.5h6" />
      <path d="M10 2.5h2.5a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H10" />
    </>
  ),
  unread: <circle cx="8" cy="8" r="3" fill="currentColor" />,
};

export function Glyph({ name }: { name: GlyphName }) {
  return (
    <svg
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {PATHS[name]}
    </svg>
  );
}
