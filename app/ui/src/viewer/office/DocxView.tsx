import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { viewerOpenDefault } from "../../api";
import type { KindViewProps } from "../types";
import { viewerBytes } from "../viewerApi";
import { renderDocx } from "./docxLibrary";
import { blockLinkClicks, makeLinksInert } from "./inertLinks";
import "./office.css";

const GUTTER = 16;

// :host raises these above the library's own rules for the same classes.
const SHADOW_CSS = `
:host { display: block; }
.sizer { margin: 0 auto; overflow: hidden; }
.pages { width: max-content; transform-origin: 0 0; }
:host .docx-wrapper { background: transparent; padding: ${GUTTER}px ${GUTTER}px 0; }
:host .docx-wrapper > section.docx {
  margin-bottom: ${GUTTER}px;
  background: #fff;
  color: #000;
  box-shadow: 0 1px 4px rgb(0 0 0 / 35%);
}
a[aria-disabled="true"] { cursor: default; }
`;

type Parts = { root: ShadowRoot; styles: HTMLElement; sizer: HTMLElement; body: HTMLElement };
type Zoom = "fit" | "full";
type Saved = { top: number; height: number };

function attach(host: HTMLElement): Parts {
  const root = host.shadowRoot ?? host.attachShadow({ mode: "open" });
  const base = document.createElement("style");
  base.textContent = SHADOW_CSS;
  const styles = document.createElement("div");
  const sizer = document.createElement("div");
  sizer.className = "sizer";
  const body = document.createElement("div");
  body.className = "pages";
  sizer.append(body);
  root.replaceChildren(base, styles, sizer);
  return { root, styles, sizer, body };
}

// Each render gets its own containers, so an older render that finishes late writes into
// detached nodes instead of over the newer document.
function freshContainers(p: Parts): { styles: HTMLElement; body: HTMLElement } {
  const styles = document.createElement("div");
  const body = document.createElement("div");
  body.className = "pages";
  body.style.transform = p.body.style.transform;
  p.styles.replaceWith(styles);
  p.body.replaceWith(body);
  p.styles = styles;
  p.body = body;
  return { styles, body };
}

function pageWidth(root: ShadowRoot): number {
  let widest = 0;
  for (const page of root.querySelectorAll<HTMLElement>("section.docx")) {
    widest = Math.max(widest, page.offsetWidth);
  }
  return widest;
}

export function DocxView({ file, reloadKey }: KindViewProps) {
  const host = useRef<HTMLDivElement>(null);
  const scroller = useRef<HTMLElement>(null);
  const parts = useRef<Parts | null>(null);
  const saved = useRef<Saved | null>(null);
  const restored = useRef(0);
  const [failed, setFailed] = useState(false);
  const [zoom, setZoom] = useState<Zoom>("fit");
  const [page, setPage] = useState(0);
  const [view, setView] = useState(0);
  const [height, setHeight] = useState(0);
  const [rendered, setRendered] = useState(0);

  useLayoutEffect(() => {
    if (!host.current) return;
    const p = attach(host.current);
    parts.current = p;
    const unblock = blockLinkClicks(p.root);
    return () => {
      unblock();
      parts.current = null;
    };
  }, []);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey reads the file again
  useEffect(() => {
    let live = true;
    (async () => {
      const bytes = await viewerBytes(file.id);
      const p = parts.current;
      const el = scroller.current;
      if (!live || !p || !el) return;
      // A run cut short by a newer one leaves the offset of the last shown pages.
      saved.current ??= { top: el.scrollTop, height: el.scrollHeight };
      const { styles, body } = freshContainers(p);
      await renderDocx(bytes, body, styles);
      if (!live) return;
      makeLinksInert(p.root);
      setPage(pageWidth(p.root));
      setView(el.clientWidth);
      setHeight(body.offsetHeight);
      setFailed(false);
      setRendered((n) => n + 1);
    })().catch(() => live && setFailed(true));
    return () => {
      live = false;
    };
  }, [file.id, reloadKey]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: each render brings a new body to watch
  useEffect(() => {
    const el = scroller.current;
    const body = parts.current?.body;
    if (!el || !body || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      setView(el.clientWidth);
      // A newer render swaps this body out, and a detached body reports no height.
      if (body.isConnected) setHeight(body.offsetHeight);
    });
    observer.observe(el);
    observer.observe(body);
    return () => observer.disconnect();
  }, [rendered]);

  const natural = page > 0 ? page + 2 * GUTTER : 0;
  const scale = zoom === "fit" && natural > 0 && view > 0 ? Math.min(1, view / natural) : 1;

  useLayoutEffect(() => {
    const p = parts.current;
    if (!p) return;
    p.body.style.transform = `scale(${scale})`;
    p.sizer.style.width = natural > 0 ? `${natural * scale}px` : "";
    p.sizer.style.height = height > 0 ? `${height * scale}px` : "";
    const el = scroller.current;
    const was = saved.current;
    // Only the pass that shows a new render restores; a zoom or resize meanwhile keeps the offset.
    if (!el || !was || rendered <= restored.current) return;
    restored.current = rendered;
    saved.current = null;
    const now = el.scrollHeight;
    el.scrollTop = was.height > 0 && now !== was.height ? (was.top / was.height) * now : was.top;
  }, [scale, natural, height, rendered]);

  return (
    <div className="office-view">
      <fieldset className="office-toolbar" aria-label="Zoom">
        <button type="button" aria-pressed={zoom === "fit"} onClick={() => setZoom("fit")}>
          Fit width
        </button>
        <button type="button" aria-pressed={zoom === "full"} onClick={() => setZoom("full")}>
          100%
        </button>
      </fieldset>
      {failed && (
        <div className="office-failed" role="alert">
          <p>This document could not be shown</p>
          <button type="button" onClick={() => void viewerOpenDefault(file.id).catch(() => {})}>
            Open in default app
          </button>
        </div>
      )}
      <section
        ref={scroller}
        className="office-pages"
        hidden={failed}
        aria-label={file.name}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the webview gives a scroll container no focus, so keys could not scroll it
        tabIndex={0}
      >
        <div ref={host} />
      </section>
    </div>
  );
}

export default DocxView;
