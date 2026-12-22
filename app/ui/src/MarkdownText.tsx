import type { ReactNode } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";

type InertProps = { children?: ReactNode; href?: string; alt?: string };

// Links and images from agent output never navigate or fetch anything.
const Inert = ({ children, href, alt }: InertProps) => (
  <span className="link" title={href}>
    {children ?? alt}
  </span>
);

export function MarkdownText({ text }: { text: string }) {
  return (
    <Markdown remarkPlugins={[remarkGfm]} components={{ a: Inert, img: Inert }}>
      {text}
    </Markdown>
  );
}
