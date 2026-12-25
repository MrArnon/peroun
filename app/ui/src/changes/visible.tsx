import type { ReactNode } from "react";

function hidden(c: number): boolean {
  return (
    (c < 0x20 && c !== 0x09) ||
    c === 0x061c ||
    (c >= 0x200b && c <= 0x200f) ||
    (c >= 0x202a && c <= 0x202e) ||
    c === 0x2060 ||
    (c >= 0x2066 && c <= 0x2069) ||
    c === 0xfeff
  );
}

const codeOf = (c: number) => `U+${c.toString(16).toUpperCase().padStart(4, "0")}`;

export function hiddenCharacters(text: string): string[] {
  const found = new Set<string>();
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    if (hidden(c)) found.add(codeOf(c));
  }
  return [...found];
}

export function visibleText(text: string): ReactNode {
  const out: ReactNode[] = [];
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    if (!hidden(c)) continue;
    if (i > start) out.push(text.slice(start, i));
    const code = codeOf(c);
    out.push(
      <span key={i} className="text-control" title={`Hidden character ${code}`}>
        {`<${code}>`}
      </span>,
    );
    start = i + 1;
  }
  if (out.length === 0) return text;
  if (start < text.length) out.push(text.slice(start));
  return out;
}
