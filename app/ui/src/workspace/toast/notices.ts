import { NOTICES_MAX } from "../../releaseLimits";
import type { Attention } from "../attention";
import type { ShownAsk } from "./signal";

export const STATE_WORD: Record<Attention, string> = {
  needsYou: "needs your input",
  finished: "finished",
  failed: "failed",
};

const TITLE_MAX_BYTES = 120;

const hidden = (c: number) =>
  c < 32 ||
  (c >= 0x7f && c <= 0x9f) ||
  c === 0x61c ||
  (c >= 0x200b && c <= 0x200f) ||
  (c >= 0x202a && c <= 0x202e) ||
  (c >= 0x2060 && c <= 0x2064) ||
  (c >= 0x2066 && c <= 0x2069) ||
  c === 0xfeff ||
  (c >= 0xe0000 && c <= 0xe007f);

const bytes = (c: number) => (c < 0x80 ? 1 : c < 0x800 ? 2 : c < 0x10000 ? 3 : 4);

/** The same cleaning the system notification's title gets. */
export function noticeTitle(raw: string): string {
  const cs = Array.from(raw, (ch) => ch.codePointAt(0) ?? 0);
  const skip = (i: number, lo: number, hi: number) => {
    while (i < cs.length && cs[i] >= lo && cs[i] <= hi) i++;
    return i;
  };
  let out = "";
  for (let i = 0; i < cs.length; i++) {
    const c = cs[i];
    if (c === 0x1b) {
      const next = cs[i + 1];
      if (next === 0x5b) {
        i = skip(i + 2, 0x20, 0x3f);
        if (!(cs[i] >= 0x40 && cs[i] <= 0x7e)) i--;
      } else if (next === 0x5d) {
        i += 2;
        while (i < cs.length && cs[i] !== 7 && cs[i] !== 0x1b) i++;
        if (cs[i] === 0x1b && cs[i + 1] === 0x5c) i++;
      } else {
        i = skip(i + 1, 0x20, 0x2f);
        if (!(cs[i] >= 0x30 && cs[i] <= 0x7e)) i--;
      }
    } else if (c === 9 || c === 10) out += " ";
    else if (!hidden(c)) out += String.fromCodePoint(c);
  }
  const line = out.split(/\s+/).filter(Boolean).join(" ");
  let cut = "";
  let size = 0;
  for (const ch of line) {
    size += bytes(ch.codePointAt(0) ?? 0);
    if (size > TITLE_MAX_BYTES) return `${cut}…`;
    cut += ch;
  }
  return line || "Peroun";
}

/** Adds the new asks, oldest first, keeping the newest `NOTICES_MAX`. */
export function addNotices(list: ShownAsk[], fresh: ShownAsk[]): ShownAsk[] {
  return [...list, ...fresh].slice(-NOTICES_MAX);
}
