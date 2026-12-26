import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";
import { viewerOpenDefault } from "../../api";
import { currentPlatform } from "../../keyboard";
import type { KindViewProps } from "../types";
import { viewerBytes } from "../viewerApi";
import { findPage, type TextCache } from "./find";
import type { PdfDoc } from "./library";
import { makeWatcher, Page } from "./Page";
import "./pdf.css";

const PAD = 16;
const STEPS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4];

const stepFrom = (scale: number, direction: 1 | -1) =>
  direction > 0
    ? (STEPS.find((s) => s > scale + 1e-6) ?? STEPS[STEPS.length - 1])
    : ([...STEPS].reverse().find((s) => s < scale - 1e-6) ?? STEPS[0]);

type Open = { doc: PdfDoc; base: { w: number; h: number }; gen: number };
type Keep = { n: number; frac: number };

export function PdfView({ file, reloadKey }: KindViewProps) {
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
  const scroller = useRef<HTMLDivElement>(null);
  const watcher = useRef(makeWatcher(() => scroller.current)).current;
  const texts = useRef<TextCache>(new Map());
  const keep = useRef<Keep | null>(null);
  const shown = useRef(false);
  const generation = useRef(0);
  const jumped = useRef<number | null>(null);
  const pageRef = useRef(page);
  pageRef.current = page;

  const doc = open?.doc ?? null;
  const fit = open && viewW > 0 ? (viewW - 2 * PAD) / open.base.w : 1;
  const scale = zoom ?? fit;

  const boxOf = (n: number) =>
    scroller.current?.querySelector<HTMLElement>(`.pdf-page[data-page="${n}"]`) ?? null;

  // Where the shown page sits in the view, so a zoom or a reload can keep it there.
  const place = (): Keep => {
    const n = pageRef.current;
    const box = boxOf(n);
    const el = scroller.current;
    const frac =
      box && el && box.offsetHeight > 0
        ? (el.scrollTop + PAD - box.offsetTop) / box.offsetHeight
        : 0;
    return { n, frac: Math.max(0, Math.min(1, frac)) };
  };

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey opens the file again
  useEffect(() => {
    let live = true;
    const gen = ++generation.current;
    (async () => {
      const lib = await import("./library");
      try {
        const next = await lib.openPdf(await viewerBytes(file.id));
        if (!live) return next.destroy();
        const first = await next.page(1);
        if (!live) return next.destroy();
        if (shown.current) keep.current = { ...place(), n: Math.min(pageRef.current, next.pages) };
        shown.current = true;
        texts.current = new Map();
        setPage((p) => Math.min(p, next.pages));
        setError(null);
        setOpen({ doc: next, base: { w: first.width, h: first.height }, gen });
      } catch (e) {
        if (!live) return;
        setOpen(null);
        setError(e instanceof lib.PdfPasswordError ? "password" : "failed");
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

  useEffect(() => () => watcher.disconnect(), [watcher]);

  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const observer = new ResizeObserver(() => setViewW(el.clientWidth));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // biome-ignore lint/correctness/useExhaustiveDependencies: runs after a new document or scale is laid out
  useLayoutEffect(() => {
    const k = keep.current;
    const el = scroller.current;
    keep.current = null;
    const box = k && boxOf(k.n);
    if (!k || !el || !box) return;
    el.scrollTop = box.offsetTop - PAD + k.frac * box.offsetHeight;
  }, [open, scale]);

  useEffect(() => setDraft(String(page)), [page]);

  const goTo = (n: number) => {
    if (!doc) return;
    const target = Math.max(1, Math.min(doc.pages, Math.round(n)));
    setPage(target);
    jumped.current = target;
    boxOf(target)?.scrollIntoView({ block: "start" });
  };

  const zoomTo = (next: number | null) => {
    keep.current = place();
    setZoom(next);
  };

  const onScroll = () => {
    const el = scroller.current;
    if (!el || !doc) return;
    const atEnd = el.scrollTop > 0 && el.scrollTop + el.clientHeight >= el.scrollHeight - 1;
    // A page jumped to near the end cannot reach the top of the view; it stays the shown one.
    const j = jumped.current;
    jumped.current = null;
    if (atEnd) return setPage(j ?? doc.pages);
    const line = el.scrollTop + el.clientHeight * 0.3;
    let n = 1;
    for (const box of el.querySelectorAll<HTMLElement>(".pdf-page")) {
      if (box.offsetTop > line) break;
      n = Number(box.dataset.page);
    }
    setPage(n);
  };

  const search = async () => {
    if (!doc || !query) return;
    const from = none ? 1 : found !== null ? found + 1 : pageRef.current;
    const n = await findPage(doc, texts.current, query, from);
    setNone(n === null);
    setFound(n);
    if (n !== null) goTo(n);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const mod = currentPlatform() === "mac" ? e.metaKey : e.ctrlKey;
    if (mod && !e.altKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      setFinding(true);
      scroller.current?.parentElement?.querySelector<HTMLInputElement>(".pdf-find input")?.focus();
    }
  };

  const closeFind = () => {
    setFinding(false);
    setQuery("");
    setFound(null);
    setNone(false);
  };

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
        onClick={() => void viewerOpenDefault(file.id)}
      >
        Open in default app
      </button>
    </div>
  ) : null;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: find opens from anywhere in the view
    <div className="pdf-view" onKeyDown={onKeyDown}>
      {failure ?? (
        <div className="pdf-toolbar" role="toolbar" aria-label="PDF">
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
          {none ? <span role="status">No more matches</span> : null}
          <button type="button" className="toolbar-button" onClick={closeFind}>
            Done
          </button>
        </div>
      ) : null}
      <div ref={scroller} className="pdf-scroller" hidden={!!error} onScroll={onScroll}>
        {open ? (
          <div className="pdf-pages" key={open.gen}>
            {Array.from({ length: open.doc.pages }, (_, i) => (
              <Page
                // biome-ignore lint/suspicious/noArrayIndexKey: a document's pages are fixed
                key={i + 1}
                doc={open.doc}
                n={i + 1}
                base={open.base}
                scale={scale}
                watcher={watcher}
                query={finding ? query : ""}
              />
            ))}
          </div>
        ) : null}
      </div>
    </div>
  );
}

export default PdfView;
