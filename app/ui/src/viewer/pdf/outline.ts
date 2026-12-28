import type { PdfDoc } from "./library";
import { OUTLINE_MAX_DEPTH, OUTLINE_MAX_ITEMS, OUTLINE_TITLE_MAX } from "./limits";

export type RawOutline = {
  title: string;
  dest: string | unknown[] | null;
  url: string | null;
  unsafeUrl?: string;
  items: RawOutline[];
};

export type OutlineItem = {
  id: string;
  level: number;
  title: string;
  dest: string | unknown[] | null;
  address: string | null;
  parent: OutlineItem | null;
  children: OutlineItem[];
};

export type Outline = { items: OutlineItem[]; cut: boolean };

export type Place = { page: number; left: number; top: number | null };

function cutTitle(title: unknown): string {
  const chars = Array.from(typeof title === "string" ? title : "");
  return chars.length <= OUTLINE_TITLE_MAX
    ? chars.join("")
    : `${chars.slice(0, OUTLINE_TITLE_MAX - 1).join("")}…`;
}

// Depth first, in document order, so the cut keeps what comes first in the document.
export function walkOutline(raw: RawOutline[] | null | undefined): Outline {
  let count = 0;
  let cut = false;
  const walk = (nodes: RawOutline[], level: number, parent: OutlineItem | null) => {
    const out: OutlineItem[] = [];
    for (const n of nodes) {
      if (count >= OUTLINE_MAX_ITEMS) {
        cut = true;
        break;
      }
      const dest = typeof n.dest === "string" || Array.isArray(n.dest) ? n.dest : null;
      const link = n.url ?? n.unsafeUrl ?? null;
      const it: OutlineItem = {
        id: String(count++),
        level,
        title: cutTitle(n.title),
        dest,
        address: dest === null && typeof link === "string" ? link : null,
        parent,
        children: [],
      };
      const kids = Array.isArray(n.items) ? n.items : [];
      if (kids.length > 0) {
        if (level >= OUTLINE_MAX_DEPTH) cut = true;
        else it.children = walk(kids, level + 1, it);
      }
      out.push(it);
    }
    return out;
  };
  return { items: walk(Array.isArray(raw) ? raw : [], 1, null), cut };
}

const isRef = (r: unknown): r is object => typeof r === "object" && r !== null;

// The one-based page and, for an XYZ destination with a top, that place in page units.
export async function placeOf(doc: PdfDoc, dest: OutlineItem["dest"]): Promise<Place | null> {
  const explicit = typeof dest === "string" ? await doc.getDestination?.(dest) : dest;
  if (!Array.isArray(explicit)) return null;
  const [target, mode, left, top] = explicit;
  let index: number | null = null;
  if (Number.isInteger(target)) index = target as number;
  else if (isRef(target) && doc.getPageIndex) index = await doc.getPageIndex(target);
  if (index === null || index < 0 || index >= doc.pages) return null;
  const xyz = isRef(mode) && (mode as { name?: unknown }).name === "XYZ";
  return {
    page: index + 1,
    left: xyz && typeof left === "number" ? left : 0,
    top: xyz && typeof top === "number" ? top : null,
  };
}
