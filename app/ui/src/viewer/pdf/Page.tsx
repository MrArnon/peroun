import { useEffect, useRef, useState } from "react";
import { markMatches } from "./find";
import type { PdfDoc, PdfPage } from "./library";

type Near = (near: boolean) => void;

export type Watcher = {
  watch(el: Element, near: Near): () => void;
  resize(): void;
  disconnect(): void;
};

// A page renders within one view height of the view and lets its canvas go beyond three.
export function makeWatcher(root: () => HTMLElement | null): Watcher {
  const handlers = new Map<Element, Near>();
  let observers: IntersectionObserver[] | null = null;
  let height = 0;
  const make = () => {
    const el = root();
    const h = el?.clientHeight || window.innerHeight;
    height = h;
    const near = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) handlers.get(e.target)?.(true);
      },
      { root: el, rootMargin: `${h}px 0px` },
    );
    const far = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (!e.isIntersecting) handlers.get(e.target)?.(false);
      },
      { root: el, rootMargin: `${3 * h}px 0px` },
    );
    return [near, far];
  };
  return {
    watch(el, near) {
      observers ??= make();
      handlers.set(el, near);
      for (const o of observers) o.observe(el);
      return () => {
        handlers.delete(el);
        for (const o of observers ?? []) o.unobserve(el);
      };
    },
    resize() {
      const h = root()?.clientHeight ?? 0;
      if (!observers || h <= 0 || Math.abs(h - height) < height / 4) return;
      for (const o of observers) o.disconnect();
      observers = make();
      for (const el of handlers.keys()) for (const o of observers) o.observe(el);
    },
    disconnect() {
      for (const o of observers ?? []) o.disconnect();
      observers = null;
      handlers.clear();
    },
  };
}

// The library's own viewer keeps a canvas within this many pixels.
const MAX_PIXELS = 2 ** 25;

export function renderScale(size: { width: number; height: number }, scale: number, dpr: number) {
  const want = scale * dpr;
  const area = size.width * size.height;
  return area > 0 ? Math.min(want, Math.sqrt(MAX_PIXELS / area)) : want;
}

type Props = {
  doc: PdfDoc;
  n: number;
  base: { w: number; h: number };
  scale: number;
  watcher: Watcher;
  query: string;
  onSize?: (n: number, height: number) => void;
};

export function Page({ doc, n, base, scale, watcher, query, onSize }: Props) {
  const [page, setPage] = useState<PdfPage | null>(null);
  const [near, setNear] = useState(false);
  const [layer, setLayer] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const text = useRef<HTMLDivElement>(null);
  const nearRef = useRef(near);
  nearRef.current = near;

  useEffect(() => {
    let live = true;
    doc.page(n).then(
      (p) => {
        if (!live) return;
        setPage(p);
        if (p.height !== base.h) onSize?.(n, p.height);
      },
      () => {},
    );
    return () => {
      live = false;
    };
  }, [doc, n, base.h, onSize]);

  useEffect(() => {
    const el = box.current;
    return el ? watcher.watch(el, setNear) : undefined;
  }, [watcher]);

  useEffect(() => {
    const c = canvas.current;
    const t = text.current;
    if (!near || !page || !c || !t) return;
    let live = true;
    const task = page.render(c, renderScale(page, scale, window.devicePixelRatio || 1));
    task.promise
      .then(() => (live ? page.textLayer(t, scale) : undefined))
      .then(() => live && setLayer((v) => v + 1))
      .catch(() => {});
    return () => {
      live = false;
      task.cancel();
      // Frees the bitmap at once; a canvas waiting for collection still holds it.
      if (!nearRef.current) {
        c.width = 0;
        c.height = 0;
      }
    };
  }, [near, page, scale]);

  useEffect(() => {
    if (layer > 0 && text.current) markMatches(text.current, query);
  }, [layer, query]);

  const w = (page?.width ?? base.w) * scale;
  const h = (page?.height ?? base.h) * scale;
  return (
    <div ref={box} className="pdf-page" data-page={n} style={{ width: w, height: h }}>
      {near ? (
        // biome-ignore lint/a11y/noAriaHiddenOnFocusable: a canvas takes no focus; the text layer carries the text
        <canvas ref={canvas} aria-hidden="true" />
      ) : null}
      {near ? <div ref={text} className="textLayer" /> : null}
    </div>
  );
}
