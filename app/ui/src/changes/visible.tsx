import { Fragment, type ReactNode } from "react";

// Controls, format and default-ignorable characters, line and paragraph separators. Tag
// characters and variation selectors are default-ignorable, so hidden text shows as marks.
const RANGES: [number, number][] = [
  [0x00, 0x08],
  [0x0a, 0x1f],
  [0x7f, 0x9f],
  [0xad, 0xad],
  [0x034f, 0x034f],
  [0x061c, 0x061c],
  [0x115f, 0x1160],
  [0x17b4, 0x17b5],
  [0x180b, 0x180f],
  [0x200b, 0x200f],
  [0x2028, 0x202e],
  [0x2060, 0x206f],
  [0x3164, 0x3164],
  [0xfe00, 0xfe0f],
  [0xfeff, 0xfeff],
  [0xffa0, 0xffa0],
  [0xfff0, 0xfffb],
  [0x1bca0, 0x1bca3],
  [0x1d173, 0x1d17a],
  [0xe0000, 0xe0fff],
];

/** The same set by code point ranges, for a check that needs no Unicode property escapes. */
export const hiddenByRanges = (c: number) => RANGES.some(([lo, hi]) => c >= lo && c <= hi);

// Every supported webview has Unicode property escapes.
const BY_PROPERTY = /[\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}\p{Zl}\p{Zp}]/u;

const hidden = (c: number) => c !== 0x09 && BY_PROPERTY.test(String.fromCodePoint(c));

const codeOf = (c: number) => `U+${c.toString(16).toUpperCase().padStart(4, "0")}`;

// Hidden and bidirectional characters show as marks, so text from an agent cannot disguise itself.
const HIDDEN_ALL = new RegExp(BY_PROPERTY.source, "gu");
export const withMarks = (text: string) =>
  text.replace(HIDDEN_ALL, (ch) => `<${codeOf(ch.codePointAt(0) ?? 0)}>`);

export function hiddenCharacters(text: string): string[] {
  const found = new Set<string>();
  for (const ch of text) {
    const c = ch.codePointAt(0) ?? 0;
    if (hidden(c)) found.add(codeOf(c));
  }
  return [...found];
}

export function visibleText(text: string): ReactNode {
  const out: ReactNode[] = [];
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    const c = text.codePointAt(i) ?? 0;
    const end = i + (c > 0xffff ? 1 : 0);
    if (!hidden(c)) {
      i = end;
      continue;
    }
    if (i > start) out.push(text.slice(start, i));
    const code = codeOf(c);
    out.push(
      <span key={i} className="text-control" title={`Hidden character ${code}`}>
        {`<${code}>`}
      </span>,
    );
    i = end;
    start = i + 1;
  }
  if (out.length === 0) return text;
  if (start < text.length) out.push(text.slice(start));
  return out;
}

/** As `visibleText`, keeping line breaks for text shown in lines. */
export const visibleLines = (text: string): ReactNode =>
  text.split(/\r?\n/).map((line, n) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: lines of one fixed text
    <Fragment key={n}>
      {n > 0 && "\n"}
      {visibleText(line)}
    </Fragment>
  ));
