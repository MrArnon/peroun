import type { PdfDoc } from "./library";

// Page texts, lower-cased, read from the document only when a search reaches them.
export type TextCache = Map<number, string>;

export async function findPage(
  doc: PdfDoc,
  cache: TextCache,
  query: string,
  from: number,
): Promise<number | null> {
  const q = query.toLowerCase();
  if (!q) return null;
  for (let n = Math.max(1, from); n <= doc.pages; n++) {
    let text = cache.get(n);
    if (text === undefined) {
      text = (await (await doc.page(n)).text()).toLowerCase();
      cache.set(n, text);
    }
    if (text.includes(q)) return n;
  }
  return null;
}

// A match split across two text spans finds its page but is not marked there.
export function markMatches(container: HTMLElement, query: string): void {
  for (const mark of container.querySelectorAll("mark.pdf-match"))
    mark.replaceWith(...mark.childNodes);
  container.normalize();
  const q = query.toLowerCase();
  if (!q) return;
  const walker = document.createTreeWalker(container, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) nodes.push(n as Text);
  for (const node of nodes) {
    const text = node.data;
    const lower = text.toLowerCase();
    if (lower.length !== text.length || !lower.includes(q)) continue;
    const parts: Node[] = [];
    let at = 0;
    for (let i = lower.indexOf(q); i >= 0; i = lower.indexOf(q, at)) {
      if (i > at) parts.push(document.createTextNode(text.slice(at, i)));
      const mark = document.createElement("mark");
      mark.className = "pdf-match";
      mark.textContent = text.slice(i, i + q.length);
      parts.push(mark);
      at = i + q.length;
    }
    if (at < text.length) parts.push(document.createTextNode(text.slice(at)));
    node.replaceWith(...parts);
  }
}
