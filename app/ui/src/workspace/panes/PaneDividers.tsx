import {
  type JSX,
  type KeyboardEvent,
  type PointerEvent,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { PANE_KEY_BIG_STEP_PCT, PANE_KEY_STEP_PCT } from "../../releaseLimits";
import { clampWeights, DIVIDER_PX, normalised, paneMinimum, sumOf } from "./clampWeights";

type Props = {
  sizes: number[];
  onResize: (sizes: number[]) => void;
  root: RefObject<HTMLElement | null>;
};

type Line = { at: number; left: number; pair: number; lo: number; hi: number };

const rowOf = (el: HTMLElement, count: number) =>
  el.getBoundingClientRect().width - DIVIDER_PX * (count - 1);

// The line between panes `at` and `at + 1`; a pane already below the minimum may only widen.
function lineOf(sizes: number[], at: number, rowPx: number): Line {
  const total = sumOf(sizes);
  const [left, right] = [sizes[at], sizes[at + 1]].map((s) => (s / total) * rowPx);
  const min = paneMinimum(rowPx, sizes.length);
  const pair = left + right;
  return { at, left, pair, lo: Math.min(left, min), hi: pair - Math.min(right, min) };
}

const within = (line: Line, x: number) => Math.min(line.hi, Math.max(line.lo, x));

function placed(sizes: number[], line: Line, left: number): number[] {
  const weight = sizes[line.at] + sizes[line.at + 1];
  const next = [...sizes];
  next[line.at] = (weight * left) / line.pair;
  next[line.at + 1] = weight - next[line.at];
  return normalised(next);
}

export default function PaneDividers({ sizes, onResize, root }: Props): JSX.Element | null {
  const [host, setHost] = useState<HTMLElement | null>(null);
  const [dragging, setDragging] = useState<number | null>(null);
  const latest = useRef({ sizes, onResize });
  latest.current = { sizes, onResize };
  const drag = useRef<{ line: Line; x: number; last: number; sizes: number[] } | null>(null);
  const count = sizes.length;

  useLayoutEffect(() => {
    const el = root.current;
    setHost(el);
    return () => {
      if (el) delete el.dataset.resizing;
    };
  }, [root]);

  useEffect(() => {
    const el = root.current;
    if (!el || count < 2 || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      const now = latest.current;
      const next = clampWeights(now.sizes, rowOf(el, now.sizes.length));
      if (next !== now.sizes) now.onResize(next);
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [root, count]);

  if (!host || count < 2) return null;

  const lineAt = (at: number) => lineOf(sizes, at, rowOf(host, count));
  const equal = (at: number) => {
    const line = lineAt(at);
    onResize(placed(sizes, line, line.pair / 2));
  };

  const stop = () => {
    drag.current = null;
    setDragging(null);
    delete host.dataset.resizing;
  };

  const down = (e: PointerEvent<HTMLDivElement>, at: number) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    const line = lineAt(at);
    drag.current = { line, x: e.clientX, last: line.left, sizes };
    setDragging(at);
    host.dataset.resizing = "";
  };

  const move = (e: PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    const left = within(d.line, d.line.left + e.clientX - d.x);
    if (left === d.last) return;
    d.last = left;
    onResize(placed(d.sizes, d.line, left));
  };

  const key = (e: KeyboardEvent<HTMLDivElement>, at: number) => {
    if (e.key === "Enter") {
      e.preventDefault();
      equal(at);
      return;
    }
    const line = lineAt(at);
    const step = ((e.shiftKey ? PANE_KEY_BIG_STEP_PCT : PANE_KEY_STEP_PCT) / 100) * line.pair;
    const to: Record<string, number> = {
      ArrowLeft: line.left - step,
      ArrowRight: line.left + step,
      Home: line.lo,
      End: line.hi,
    };
    if (!(e.key in to)) return;
    e.preventDefault();
    onResize(placed(sizes, line, within(line, to[e.key])));
  };

  const dividers = sizes.slice(1).map((_, at) => (
    // biome-ignore lint/a11y/useSemanticElements: a splitter takes focus and keys; a rule does not
    <div
      // biome-ignore lint/suspicious/noArrayIndexKey: one divider per gap, in order
      key={at}
      role="separator"
      aria-orientation="vertical"
      aria-label={`Resize panes ${at + 1} and ${at + 2}`}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round((sizes[at] / (sizes[at] + sizes[at + 1])) * 100)}
      tabIndex={0}
      className="pane-divider"
      data-dragging={dragging === at ? "" : undefined}
      style={{ gridColumn: 2 * at + 2, gridRow: 1 }}
      onPointerDown={(e) => down(e, at)}
      onPointerMove={move}
      onPointerUp={stop}
      onPointerCancel={stop}
      onLostPointerCapture={stop}
      onKeyDown={(e) => key(e, at)}
      onDoubleClick={() => equal(at)}
    />
  ));
  return createPortal(dividers, host);
}
