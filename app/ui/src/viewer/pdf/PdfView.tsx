import {
  type FocusEvent,
  type KeyboardEvent,
  type RefObject,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { viewerOpenDefault } from "../../api";
import { currentPlatform } from "../../keyboard";
import { useNotice } from "../header/useNotice";
import type { KindViewProps } from "../types";
import { viewerBytes } from "../viewerApi";
import { findPage, type TextCache } from "./find";
import type { PdfDoc } from "./library";
// The stems Outline and outline differ only in case, so both imports name their extension.
import { Outline } from "./Outline.tsx";
import { type Outline as OutlineData, type OutlineItem, placeOf, walkOutline } from "./outline.ts";
import { makeWatcher, Page } from "./Page";
import "./pdf.css";

const PAD = 16;
// Matches the gap between pages in pdf.css.
const GAP = 12;
// Pages mount within this many of the shown ones, and never more than MOST at once.
const AROUND = 2;
const MOST = 64;
// Web views stop laying out a box near 2^25 px, so the pages scroll in a window shorter than that.
const SPAN = 16_000_000;
const STEPS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4];

// Style lengths can serialise to six significant digits, so a long spacer is split into a
// rounded-down part and the small rest, which together keep its exact height.
const spacerParts = (px: number): number[] => {
  const kept = (v: number) => Number(v.toPrecision(6));
  const room = px - GAP;
  if (kept(px) === px || room <= 0) return [px];
  let head = kept(room);
  if (head > room) head = kept(head - 10 ** (Math.floor(Math.log10(room)) - 5));
  return [head, room - head];
};

const stepFrom = (scale: number, direction: 1 | -1) =>
  direction > 0
    ? (STEPS.find((s) => s > scale + 1e-6) ?? STEPS[STEPS.length - 1])
    : ([...STEPS].reverse().find((s) => s < scale - 1e-6) ?? STEPS[0]);

const MOVES: Record<string, (at: number, count: number) => number> = {
  ArrowRight: (at, count) => (at + 1) % count,
  ArrowLeft: (at, count) => (at - 1 + count) % count,
  Home: () => 0,
  End: (_, count) => count - 1,
};

// One tab stop in the toolbar; arrow keys, Home and End move between its controls.
function useRoving(bar: RefObject<HTMLDivElement | null>) {
  const stop = useRef<HTMLElement | null>(null);
  const controls = (el: HTMLElement) => [
    ...el.querySelectorAll<HTMLElement>("button:not(:disabled), input"),
  ];
  const apply = () => {
    const el = bar.current;
    if (!el) return;
    const list = controls(el);
    const current = stop.current && list.includes(stop.current) ? stop.current : list[0];
    for (const c of el.querySelectorAll<HTMLElement>("button, input"))
      c.tabIndex = c === current ? 0 : -1;
  };
  useLayoutEffect(apply);
  const onFocus = (e: FocusEvent) => {
    if (e.target === e.currentTarget) return;
    stop.current = e.target as HTMLElement;
    apply();
  };
  const onKeyDown = (e: KeyboardEvent) => {
    const move = MOVES[e.key];
    const el = bar.current;
    if (!move || !el || e.target instanceof HTMLInputElement) return;
    if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
    const list = controls(el);
    const at = list.indexOf(e.target as HTMLElement);
    if (at < 0) return;
    e.preventDefault();
    list[move(at, list.length)]?.focus();
  };
  return { onFocus, onKeyDown };
}

type Open = { doc: PdfDoc; base: { w: number; h: number }; gen: number };
type Keep = { n: number; frac: number };

export function PdfView({ file, reloadKey }: KindViewProps) {
  const { notice, run } = useNotice();
  const [open, setOpen] = useState<Open | null>(null);
  const [error, setError] = useState<"password" | "failed" | null>(null);
  const [page, setPage] = useState(1);
  const [draft, setDraft] = useState("1");
  const [zoom, setZoom] = useState<number | null>(null);
  const [viewW, setViewW] = useState(0);
  const [finding, setFinding] = useState(false);
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<number | null>(null);
  const [none, setNone] = useState(false);
  const [outline, setOutline] = useState<OutlineData | null>(null);
  const [showOutline, setShowOutline] = useState(false);
  const outlineId = useId();
  const scroller = useRef<HTMLElement>(null);
  const bar = useRef<HTMLDivElement>(null);
  const roving = useRoving(bar);
  const [watcher] = useState(() => makeWatcher(() => scroller.current));
  const texts = useRef<TextCache>(new Map());
  const keep = useRef<Keep | null>(null);
  const shown = useRef(false);
  const generation = useRef(0);
  const jumped = useRef<number | null>(null);
  const pageRef = useRef(page);
  pageRef.current = page;
  const [view, setView] = useState({ top: 0, height: 0 });
  // Heights of the pages that differ from the first one, by page number.
  const odd = useRef(new Map<number, number>());
  const [, setOddCount] = useState(0);
  // The first page of the scroll window.
  const from = useRef(1);

  const doc = open?.doc ?? null;
  const fit = open && viewW > 0 ? (viewW - 2 * PAD) / open.base.w : 1;
  const scale = zoom ?? fit;
  const geo = useRef({ baseH: 0, scale, count: 0, first: 1 });
  geo.current = { ...geo.current, baseH: open?.base.h ?? 0, scale, count: doc?.pages ?? 0 };

  // Page layout is worked out from the first page's size and the odd ones, never from the DOM.
  const heightOf = (n: number) => (odd.current.get(n) ?? geo.current.baseH) * geo.current.scale;
  const offsetOf = (n: number) => {
    const g = geo.current;
    let y = (n - 1) * (g.baseH * g.scale + GAP);
    for (const [k, h] of odd.current) if (k < n) y += (h - g.baseH) * g.scale;
    return y;
  };
  const pageAt = (y: number) => {
    const g = geo.current;
    const slot = g.baseH * g.scale + GAP;
    let at = 0;
    let from = 1;
    for (const [k, h] of [...odd.current].sort((a, b) => a[0] - b[0])) {
      if (y < at + (k - from) * slot) break;
      at += (k - from) * slot;
      const own = h * g.scale + GAP;
      if (y < at + own) return k;
      at += own;
      from = k + 1;
    }
    return Math.max(1, Math.min(g.count, from + Math.floor(Math.max(0, y - at) / slot)));
  };
  const originOf = () => offsetOf(from.current);
  const lastOf = () => {
    const end = originOf() + SPAN;
    const count = geo.current.count;
    if (offsetOf(count + 1) - GAP <= end) return count;
    return Math.max(from.current, pageAt(end) - 1);
  };
  const center = (n: number) => {
    from.current = Math.max(1, pageAt(offsetOf(n) - SPAN / 2));
  };
  // Moves the window when page n is outside it, and gives n's top in the scroll area.
  const reach = (n: number) => {
    const count = geo.current.count;
    if (offsetOf(count + 1) <= SPAN) from.current = 1;
    else if (n < from.current || (n > lastOf() - MOST && lastOf() < count)) center(n);
    return offsetOf(n) - originOf();
  };

  const onSize = useCallback((n: number, h: number) => {
    const g = geo.current;
    odd.current.set(n, h);
    const el = scroller.current;
    if (el && n >= from.current && n < g.first) el.scrollTop += (h - g.baseH) * g.scale;
    setOddCount(odd.current.size);
  }, []);

  // Where the shown page sits in the view, so a zoom or a reload can keep it there.
  const place = (): Keep => {
    const n = pageRef.current;
    const el = scroller.current;
    const h = heightOf(n);
    const frac = el && h > 0 ? (el.scrollTop + originOf() - offsetOf(n)) / h : 0;
    return { n, frac: Math.max(0, Math.min(1, frac)) };
  };

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey opens the file again
  useEffect(() => {
    let live = true;
    const gen = ++generation.current;
    (async () => {
      let lib: typeof import("./library") | null = null;
      try {
        lib = await import("./library");
        const next = await lib.openPdf(await viewerBytes(file.id));
        if (!live) return next.destroy();
        const first = await next.page(1);
        if (!live) return next.destroy();
        if (shown.current) keep.current = { ...place(), n: Math.min(pageRef.current, next.pages) };
        shown.current = true;
        texts.current = new Map();
        odd.current = new Map();
        setPage((p) => Math.min(p, next.pages));
        setError(null);
        setOpen({ doc: next, base: { w: first.width, h: first.height }, gen });
      } catch (e) {
        if (!live) return;
        setOpen(null);
        setError(lib && e instanceof lib.PdfPasswordError ? "password" : "failed");
      }
    })();
    return () => {
      live = false;
    };
  }, [file.id, reloadKey]);

  useEffect(() => {
    if (!doc) return;
    return () => doc.destroy();
  }, [doc]);

  useEffect(() => {
    setOutline(null);
    if (!doc?.getOutline) return;
    let live = true;
    doc
      .getOutline()
      .then((raw) => {
        const next = walkOutline(raw);
        if (live) setOutline(next.items.length > 0 ? next : null);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [doc]);

  useEffect(() => () => watcher.disconnect(), [watcher]);

  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const observer = new ResizeObserver(() => {
      setViewW(el.clientWidth);
      setView({ top: el.scrollTop, height: el.clientHeight });
      watcher.resize();
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [watcher]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: runs after a new document or scale is laid out
  useLayoutEffect(() => {
    const k = keep.current;
    const el = scroller.current;
    keep.current = null;
    if (!k || !el) return;
    el.scrollTop = reach(k.n) + k.frac * heightOf(k.n);
    setView({ top: el.scrollTop, height: el.clientHeight });
  }, [open, scale]);

  useEffect(() => setDraft(String(page)), [page]);

  // A depth, in page units below the page's top, scrolls to that place inside the page.
  const goTo = (n: number, depth = 0) => {
    if (!doc) return;
    const target = Math.max(1, Math.min(doc.pages, Math.round(n)));
    setPage(target);
    jumped.current = target;
    const el = scroller.current;
    if (!el) return;
    const own = odd.current.get(target) ?? geo.current.baseH;
    const inside = Math.max(0, Math.min(own, depth)) * geo.current.scale;
    el.scrollTop = reach(target) + inside;
    setView({ top: el.scrollTop, height: el.clientHeight });
  };

  const goToItem = async (it: OutlineItem) => {
    if (!doc || it.dest === null) return;
    const gen = generation.current;
    const at = await placeOf(doc, it.dest).catch(() => null);
    if (!at || gen !== generation.current) return;
    let depth = 0;
    if (at.top !== null) {
      const top = at.top;
      const p = await doc.page(at.page).catch(() => null);
      if (gen !== generation.current) return;
      depth = p?.yOf ? p.yOf(at.left, top) : (p?.height ?? 0) - top;
    }
    goTo(at.page, depth);
  };

  const zoomTo = (next: number | null) => {
    keep.current = place();
    setZoom(next);
  };

  const onScroll = () => {
    const el = scroller.current;
    if (!el || !doc) return;
    const h = el.clientHeight;
    const last = lastOf();
    // Near either end of the window, the window moves on and the view stays where it is.
    if (
      (from.current > 1 && el.scrollTop < SPAN / 4) ||
      (last < doc.pages && el.scrollTop + h > offsetOf(last + 1) - originOf() - SPAN / 4)
    ) {
      const y = el.scrollTop + originOf();
      center(pageAt(y));
      el.scrollTop = y - originOf();
    }
    setView({ top: el.scrollTop, height: h });
    const atEnd =
      el.scrollTop > 0 &&
      el.scrollTop + el.clientHeight >= el.scrollHeight - 1 &&
      lastOf() === doc.pages;
    // A page jumped to near the end cannot reach the top of the view; it stays the shown one.
    const j = jumped.current;
    jumped.current = null;
    if (atEnd) return setPage(j ?? doc.pages);
    setPage(pageAt(el.scrollTop + originOf() + el.clientHeight * 0.3 - PAD));
  };

  const search = async () => {
    if (!doc || !query) return;
    const from = none ? 1 : found !== null ? found + 1 : pageRef.current;
    const gen = generation.current;
    // A page that cannot be read, or a document a reload closed, ends the search.
    const n = await findPage(doc, texts.current, query, from).catch(() => null);
    if (gen !== generation.current) return;
    setNone(n === null);
    setFound(n);
    if (n !== null) goTo(n);
  };

  const openFind = () => {
    setFinding(true);
    scroller.current
      ?.closest(".pdf-view")
      ?.querySelector<HTMLInputElement>(".pdf-find input")
      ?.focus();
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const mod = currentPlatform() === "mac" ? e.metaKey : e.ctrlKey;
    const key = (/^[a-z]$/i.test(e.key) ? e.key : e.code.replace(/^Key/, "")).toLowerCase();
    if (mod && !e.altKey && key === "f") {
      e.preventDefault();
      openFind();
    }
  };

  const closeFind = () => {
    setFinding(false);
    setQuery("");
    setFound(null);
    setNone(false);
    scroller.current?.focus({ preventScroll: true });
  };

  const origin = originOf();
  const last = lastOf();
  const first = pageAt(view.top + origin - PAD);
  const lo = Math.max(from.current, first - AROUND);
  const hi = Math.min(last, pageAt(view.top + view.height + origin - PAD) + AROUND, lo + MOST - 1);
  geo.current.first = first;
  const mounted = Array.from({ length: Math.max(0, hi - lo + 1) }, (_, i) => lo + i);
  const upTo = offsetOf(hi + 1) - origin;
  const lead = lo > from.current ? spacerParts(offsetOf(lo) - origin - GAP) : [];
  const tail =
    hi < last
      ? spacerParts(Math.max(0, Math.min(offsetOf(last + 1) - origin, SPAN) - upTo - GAP))
      : [];

  const failure = error ? (
    <div className="pdf-failed">
      <p>
        {error === "password"
          ? "This PDF is protected by a password"
          : "This PDF could not be shown"}
      </p>
      <button
        type="button"
        className="toolbar-button"
        onClick={() => run(() => viewerOpenDefault(file.id))}
      >
        Open in default app
      </button>
      <p className="viewer-notice" role="status">
        {notice}
      </p>
    </div>
  ) : null;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: find opens from anywhere in the view
    <div className="pdf-view" onKeyDown={onKeyDown}>
      {failure ?? (
        <div
          ref={bar}
          className="pdf-toolbar"
          role="toolbar"
          aria-label="PDF"
          onFocus={roving.onFocus}
          onKeyDown={roving.onKeyDown}
        >
          <button
            type="button"
            className="toolbar-button"
            aria-label="Previous page"
            disabled={!doc || page <= 1}
            onClick={() => goTo(page - 1)}
          >
            ‹
          </button>
          <span className="pdf-count">
            Page{" "}
            <input
              type="text"
              inputMode="numeric"
              aria-label="Page"
              value={draft}
              size={Math.max(2, String(doc?.pages ?? 1).length)}
              onChange={(e) => setDraft(e.target.value)}
              onBlur={() => setDraft(String(page))}
              onKeyDown={(e) => {
                if (e.key !== "Enter") return;
                const n = Number.parseInt(draft, 10);
                if (Number.isFinite(n)) goTo(n);
                else setDraft(String(page));
              }}
            />{" "}
            of {doc?.pages ?? "…"}
          </span>
          <button
            type="button"
            className="toolbar-button"
            aria-label="Next page"
            disabled={!doc || page >= doc.pages}
            onClick={() => goTo(page + 1)}
          >
            ›
          </button>
          <span className="pdf-gap" />
          <button
            type="button"
            className="toolbar-button"
            aria-pressed={zoom === null}
            onClick={() => zoomTo(null)}
          >
            Fit width
          </button>
          <button type="button" className="toolbar-button" onClick={() => zoomTo(1)}>
            100%
          </button>
          <button
            type="button"
            className="toolbar-button"
            aria-label="Zoom out"
            onClick={() => zoomTo(stepFrom(scale, -1))}
          >
            −
          </button>
          <span className="pdf-zoom">{`${Math.round(scale * 100)}%`}</span>
          <button
            type="button"
            className="toolbar-button"
            aria-label="Zoom in"
            onClick={() => zoomTo(stepFrom(scale, 1))}
          >
            +
          </button>
          <button type="button" className="toolbar-button" disabled={!doc} onClick={openFind}>
            Find
          </button>
          {outline ? (
            <button
              type="button"
              className="toolbar-button"
              aria-expanded={showOutline}
              aria-controls={showOutline ? outlineId : undefined}
              onClick={() => setShowOutline((v) => !v)}
            >
              Outline
            </button>
          ) : null}
        </div>
      )}
      {finding && !error ? (
        <div className="pdf-find">
          <input
            type="search"
            aria-label="Find in PDF"
            // biome-ignore lint/a11y/noAutofocus: the field opens on the find shortcut
            autoFocus
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setFound(null);
              setNone(false);
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter") void search();
              else if (e.key === "Escape") closeFind();
            }}
          />
          <span role="status">{none ? "No more matches" : ""}</span>
          <button type="button" className="toolbar-button" onClick={closeFind}>
            Done
          </button>
        </div>
      ) : null}
      <div className="pdf-body">
        {outline && showOutline && !error ? (
          <Outline
            id={outlineId}
            outline={outline}
            onGo={(it) => void goToItem(it)}
            onLeave={() => scroller.current?.focus({ preventScroll: true })}
          />
        ) : null}
        <section
          ref={scroller}
          className="pdf-scroller"
          aria-label={file.name}
          hidden={!!error}
          // biome-ignore lint/a11y/noNoninteractiveTabindex: the pages take focus to scroll by keys and keep find in reach
          tabIndex={0}
          onScroll={onScroll}
          onPointerDown={() => {
            const el = scroller.current;
            if (el && !el.contains(document.activeElement)) el.focus({ preventScroll: true });
          }}
        >
          {open ? (
            <div className="pdf-pages" key={open.gen}>
              {lead.map((h, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: the parts have fixed places
                <div key={`lead-${i}`} className="pdf-spacer" style={{ height: h }} />
              ))}
              {mounted.map((n) => (
                <Page
                  key={n}
                  doc={open.doc}
                  n={n}
                  base={open.base}
                  scale={scale}
                  watcher={watcher}
                  query={finding ? query : ""}
                  onSize={onSize}
                />
              ))}
              {tail.map((h, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: the parts have fixed places
                <div key={`tail-${i}`} className="pdf-spacer" style={{ height: h }} />
              ))}
            </div>
          ) : null}
        </section>
      </div>
    </div>
  );
}

export default PdfView;
