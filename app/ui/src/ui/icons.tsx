import type { ReactNode } from "react";

export const ICON_NAMES = Object.freeze([
  "sessions",
  "files",
  "extensions",
  "settings",
  "chat",
  "terminal",
  "transcript",
  "close",
  "split",
  "plus",
  "search",
  "send",
  "stop",
  "check",
  "error",
  "spinner",
  "file",
  "folder",
  "branch",
  "chevron-right",
  "chevron-down",
  "warning",
  "info",
  "dot",
  "mode-dot",
  "brand",
  "config",
  "pencil",
  "awake",
] as const);

export type IconName = (typeof ICON_NAMES)[number];

const PATHS: Record<IconName, ReactNode> = {
  sessions: (
    <>
      <path d="M2 3h12v8H6l-3 3v-3H2z" />
    </>
  ),
  files: (
    <>
      <path d="M5 1.5h5l3 3v8H5z" />
      <path d="M3 4v10.5h8" />
    </>
  ),
  extensions: (
    <>
      <path d="M6 1.5v3M10 1.5v3M8 11.5v3" />
      <path d="M4 4.5h8v3a4 4 0 0 1-8 0z" />
    </>
  ),
  settings: (
    <>
      <circle cx="8" cy="8" r="2" />
      <path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" />
    </>
  ),
  chat: (
    <>
      <path d="M2 3h12v8H8l-3 2.5V11H2z" />
      <path d="M5 6.5h6M5 8.5h4" />
    </>
  ),
  terminal: (
    <>
      <rect x="1.5" y="2.5" width="13" height="11" rx="1.5" />
      <path d="M4.5 6l2 2-2 2M8 10.5h3.5" />
    </>
  ),
  transcript: (
    <>
      <path d="M3 2.5h10v11H3z" />
      <path d="M5.5 5.5h5M5.5 8h5M5.5 10.5h3" />
    </>
  ),
  close: (
    <>
      <path d="M3.5 3.5l9 9M12.5 3.5l-9 9" />
    </>
  ),
  split: (
    <>
      <rect x="1.5" y="2.5" width="13" height="11" rx="1.5" />
      <path d="M8 2.5v11" />
    </>
  ),
  plus: (
    <>
      <path d="M8 3v10M3 8h10" />
    </>
  ),
  search: (
    <>
      <circle cx="7" cy="7" r="4.5" />
      <path d="M10.5 10.5l3.5 3.5" />
    </>
  ),
  send: (
    <>
      <path d="M2 8l12-5-4.5 11-2-4.5z" />
    </>
  ),
  stop: (
    <>
      <rect x="3.5" y="3.5" width="9" height="9" rx="1" />
    </>
  ),
  check: (
    <>
      <path d="M3 8.5l3.5 3.5L13 4.5" />
    </>
  ),
  error: (
    <>
      <circle cx="8" cy="8" r="6" />
      <path d="M5.5 5.5l5 5M10.5 5.5l-5 5" />
    </>
  ),
  spinner: (
    <>
      <path d="M8 2a6 6 0 1 0 6 6" />
    </>
  ),
  file: (
    <>
      <path d="M4 1.5h5.5L13 5v9.5H4z" />
      <path d="M9.5 1.5V5H13" />
    </>
  ),
  folder: (
    <>
      <path d="M1.5 3.5h4.5l1.5 2h7v8h-13z" />
    </>
  ),
  branch: (
    <>
      <circle cx="4.5" cy="3.5" r="1.5" />
      <circle cx="4.5" cy="12.5" r="1.5" />
      <circle cx="11.5" cy="6" r="1.5" />
      <path d="M4.5 5v6M11.5 7.5c0 2.5-7 1.5-7 3.5" />
    </>
  ),
  "chevron-right": (
    <>
      <path d="M6 3l5 5-5 5" />
    </>
  ),
  "chevron-down": (
    <>
      <path d="M3 6l5 5 5-5" />
    </>
  ),
  warning: (
    <>
      <path d="M8 2l6.5 11.5h-13z" />
      <path d="M8 6.5v3.5M8 12v.01" />
    </>
  ),
  info: (
    <>
      <circle cx="8" cy="8" r="6" />
      <path d="M8 7.5v4M8 5v.01" />
    </>
  ),
  dot: (
    <>
      <circle cx="8" cy="8" r="2.5" />
    </>
  ),
  "mode-dot": (
    <>
      <circle cx="8" cy="8" r="4.5" fill="currentColor" />
    </>
  ),
  brand: (
    <>
      <path d="M2.97 11.27A6 6 0 1 1 8.31 13.99" />
      <path
        strokeWidth="2"
        strokeLinecap="butt"
        strokeLinejoin="miter"
        d="M11 2 6.2 7.6l3.6 1L5 14"
      />
    </>
  ),
  config: (
    <>
      <path d="M2 4h5M11 4h3M2 8h2M8 8h6M2 12h7M13 12h1" />
      <circle cx="9" cy="4" r="1.5" />
      <circle cx="6" cy="8" r="1.5" />
      <circle cx="11" cy="12" r="1.5" />
    </>
  ),
  pencil: (
    <>
      <path d="M10.5 2.5l3 3L6 13H3v-3z" />
    </>
  ),
  awake: (
    <>
      <path d="M1.5 8s2.5-4.5 6.5-4.5 6.5 4.5 6.5 4.5-2.5 4.5-6.5 4.5S1.5 8 1.5 8z" />
      <circle cx="8" cy="8" r="2" />
    </>
  ),
};

export function Icon({ name, title }: { name: IconName; title?: string }) {
  return (
    // biome-ignore lint/a11y/noSvgWithoutTitle: the title is rendered when the caller names the icon
    <svg
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      {...(title ? { role: "img" } : { "aria-hidden": true })}
    >
      {title ? <title>{title}</title> : null}
      {PATHS[name]}
    </svg>
  );
}
