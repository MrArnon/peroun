import {
  type FocusEvent,
  type KeyboardEvent,
  type PointerEvent,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { viewerOpenDefault } from "../../api";
import { currentPlatform } from "../../keyboard";
import { useNotice } from "../header/useNotice";
import { SystemPreviewSlot } from "../system/SystemPreviewSlot";
import type { KindViewProps } from "../types";
import { viewerBytes } from "../viewerApi";
import { fitScale, nextZoom, percent } from "./zoom";
import "./image.css";

type Size = { w: number; h: number };
type Point = { x: number; y: number };
type Anchor = Point & { fx: number; fy: number };
type Drag = Point & { left: number; top: number };

const modifier = (e: { metaKey: boolean; ctrlKey: boolean }) =>
  currentPlatform() === "mac" ? e.metaKey : e.ctrlKey;

const MOVES: Record<string, (at: number, count: number) => number> = {
  ArrowRight: (at, count) => (at + 1) % count,
  ArrowLeft: (at, count) => (at - 1 + count) % count,
  Home: () => 0,
  End: (_, count) => count - 1,
};

// One tab stop in the toolbar; arrow keys, Home and End move between its buttons.
function useRoving(bar: RefObject<HTMLDivElement | null>) {
  const stop = useRef<HTMLElement | null>(null);
  const controls = (el: HTMLElement) => [
    ...el.querySelectorAll<HTMLElement>("button:not(:disabled)"),
  ];
  const apply = () => {
    const el = bar.current;
    if (!el) return;
    const list = controls(el);
    const current = stop.current && list.includes(stop.current) ? stop.current : list[0];
    for (const c of el.querySelectorAll<HTMLElement>("button")) c.tabIndex = c === current ? 0 : -1;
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
    if (!move || !el || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
    const list = controls(el);
    const at = list.indexOf(e.target as HTMLElement);
    if (at < 0) return;
    e.preventDefault();
    list[move(at, list.length)]?.focus();
  };
  return { onFocus, onKeyDown };
}

export function ImageView({ file, reloadKey }: KindViewProps) {
  const { notice, run } = useNotice();
  const [src, setSrc] = useState<string | null>(null);
  const [broken, setBroken] = useState<string | null>(null);
  const [unread, setUnread] = useState(false);
  const [natural, setNatural] = useState<Size | null>(null);
  const [view, setView] = useState<Size>({ w: 0, h: 0 });
  const [zoom, setZoom] = useState<number | null>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const scroller = useRef<HTMLElement>(null);
  const img = useRef<HTMLImageElement>(null);
  const anchor = useRef<Anchor | null>(null);
  const bar = useRef<HTMLDivElement>(null);
  const roving = useRoving(bar);

  const failed = unread || (broken !== null && broken === src);
  const scale = zoom ?? (natural ? fitScale(natural, view) : 1);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey reads the bytes again
  useEffect(() => {
    let live = true;
    viewerBytes(file.id).then(
      (bytes) => {
        if (!live) return;
        setUnread(false);
        setSrc(URL.createObjectURL(new Blob([bytes], { type: file.mediaType ?? "" })));
      },
      () => {
        if (!live) return;
        setSrc(null);
        setUnread(true);
      },
    );
    return () => {
      live = false;
    };
  }, [file.id, file.mediaType, reloadKey]);

  useEffect(() => {
    if (!src) return;
    return () => URL.revokeObjectURL(src);
  }, [src]);

  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const observer = new ResizeObserver(() => setView({ w: el.clientWidth, h: el.clientHeight }));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // Keeps the point under the pointer, or the view's centre, in place across a zoom.
  const zoomTo = (next: number, at?: Point) => {
    const el = scroller.current;
    const box = img.current?.getBoundingClientRect();
    if (el && box && box.width > 0 && box.height > 0) {
      const frame = el.getBoundingClientRect();
      const x = at?.x ?? frame.left + frame.width / 2;
      const y = at?.y ?? frame.top + frame.height / 2;
      anchor.current = { x, y, fx: (x - box.left) / box.width, fy: (y - box.top) / box.height };
    }
    setZoom(next);
  };
  const step = (direction: 1 | -1, at?: Point) => zoomTo(nextZoom(scale, direction), at);
  const stepRef = useRef(step);
  stepRef.current = step;

  useLayoutEffect(() => {
    const a = anchor.current;
    const el = scroller.current;
    const box = img.current?.getBoundingClientRect();
    anchor.current = null;
    if (!a || !el || !box || scale <= 0) return;
    el.scrollLeft += box.left + a.fx * box.width - a.x;
    el.scrollTop += box.top + a.fy * box.height - a.y;
  }, [scale]);

  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (!modifier(e) || e.deltaY === 0) return;
      e.preventDefault();
      stepRef.current(e.deltaY < 0 ? 1 : -1, { x: e.clientX, y: e.clientY });
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  const onKeyDown = (e: KeyboardEvent) => {
    if (!modifier(e) || e.altKey) return;
    if (e.key === "=" || e.key === "+") step(1);
    else if (e.key === "-" || e.key === "_") step(-1);
    else if (e.key === "0") zoomTo(1);
    else return;
    e.preventDefault();
  };

  const width = natural ? natural.w * scale : undefined;
  const height = natural ? natural.h * scale : undefined;
  const pannable = !!natural && ((width ?? 0) > view.w + 0.5 || (height ?? 0) > view.h + 0.5);

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    const el = scroller.current;
    if (!pannable || e.button !== 0 || !el) return;
    e.currentTarget.setPointerCapture?.(e.pointerId);
    setDrag({ x: e.clientX, y: e.clientY, left: el.scrollLeft, top: el.scrollTop });
  };
  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const el = scroller.current;
    if (!drag || !el) return;
    el.scrollLeft = drag.left - (e.clientX - drag.x);
    el.scrollTop = drag.top - (e.clientY - drag.y);
  };
  const endDrag = () => setDrag(null);

  const failure = failed ? (
    <div className="image-failed">
      <p>{unread ? "The file could not be read" : "This image type cannot be shown here"}</p>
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
      <SystemPreviewSlot file={file} reason="undecodable" />
    </div>
  ) : null;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: zoom keys reach the view from its focused scroller
    <div className="image-view" onKeyDown={onKeyDown}>
      {failure ?? (
        <div
          ref={bar}
          className="image-toolbar"
          role="toolbar"
          aria-label="Image"
          onFocus={roving.onFocus}
          onKeyDown={roving.onKeyDown}
        >
          <button
            type="button"
            className="toolbar-button"
            aria-pressed={zoom === null}
            onClick={() => setZoom(null)}
          >
            Fit
          </button>
          <button type="button" className="toolbar-button" onClick={() => zoomTo(1)}>
            100%
          </button>
          <button
            type="button"
            className="toolbar-button"
            aria-label="Zoom out"
            onClick={() => step(-1)}
          >
            −
          </button>
          {natural ? <span className="image-zoom">{percent(scale)}</span> : null}
          <button
            type="button"
            className="toolbar-button"
            aria-label="Zoom in"
            onClick={() => step(1)}
          >
            +
          </button>
          {natural ? <span className="image-size">{`${natural.w} × ${natural.h} px`}</span> : null}
        </div>
      )}
      <section
        ref={scroller}
        className={`image-scroller${pannable ? " is-pannable" : ""}${drag ? " is-dragging" : ""}`}
        aria-label={file.name}
        hidden={failed}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the scroller takes focus to scroll and zoom by keys
        tabIndex={0}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
      >
        <div className="image-stage" style={{ width, height }}>
          {src && !failed ? (
            <img
              ref={img}
              src={src}
              alt={file.name}
              decoding="async"
              draggable={false}
              style={{ width, height }}
              onLoad={(e) => {
                const { naturalWidth: w, naturalHeight: h } = e.currentTarget;
                setNatural((old) => (old && old.w === w && old.h === h ? old : { w, h }));
              }}
              onError={() => setBroken(src)}
            />
          ) : null}
        </div>
      </section>
    </div>
  );
}

export default ImageView;
