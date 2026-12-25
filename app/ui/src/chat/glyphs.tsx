import type { ReactNode } from "react";

export type GlyphName = "image" | "tasks" | "diff";

const PATHS: Record<GlyphName, ReactNode> = {
  image: (
    <>
      <rect x="1.5" y="2.5" width="13" height="11" rx="1.5" />
      <circle cx="5.5" cy="6" r="1.2" />
      <path d="m2 12 4-4 3 3 2-2 3.5 3.5" />
    </>
  ),
  tasks: <path d="M2 4l1 1 2-2M2 8.5l1 1 2-2M2 13l1 1 2-2M7.5 4h6.5M7.5 8.5h6.5M7.5 13h6.5" />,
  diff: (
    <>
      <path d="M4.5 2v6M1.5 5h6M1.5 11.5h6" />
      <path d="M10 2.5h2.5a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H10" />
    </>
  ),
};

export const Glyph = ({ name }: { name: GlyphName }) => <GlyphSvg>{PATHS[name]}</GlyphSvg>;

export function GlyphSvg({ children }: { children: ReactNode }) {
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
      {children}
    </svg>
  );
}
