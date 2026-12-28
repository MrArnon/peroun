import { type MouseEvent, useEffect, useRef, useState } from "react";
import type { DragOptions, Gestures, TabDrag } from "./tabDrag";

type Module = typeof import("./tabDrag");

let loaded: Module | null = null;
let loading: Promise<Module> | null = null;

const load = () =>
  (loading ??= import("./tabDrag").then(
    (m) => (loaded = m),
    (e) => {
      loading = null;
      throw e;
    },
  ));

/** Tab dragging, whose gestures load after the first paint. */
export function useTabDrag(options: DragOptions) {
  const opts = useRef(options);
  opts.current = options;
  const [drag, setDrag] = useState<TabDrag | null>(null);
  const live = useRef<Gestures | null>(null);
  const held = useRef<(() => void) | null>(null);
  useEffect(() => {
    load().catch(() => {});
    return () => {
      held.current?.();
      live.current?.dispose();
    };
  }, []);
  const start = (m: Module, tabId: string, e: MouseEvent) => {
    live.current ??= m.gestures(opts, setDrag);
    live.current.onTabMouseDown(tabId, e);
  };
  const onTabMouseDown = (tabId: string, e: MouseEvent) => {
    if (loaded) return start(loaded, tabId, e);
    if (e.button !== 0) return;
    // A press before the gestures load is held, with the pointer's last move, until they do.
    held.current?.();
    const { button, altKey, ctrlKey, metaKey, shiftKey, clientX, clientY } = e;
    const press = { button, altKey, ctrlKey, metaKey, shiftKey, clientX, clientY } as MouseEvent;
    let last: globalThis.MouseEvent | null = null;
    let over = false;
    const onMove = (m: globalThis.MouseEvent) => {
      last = m;
    };
    const stop = () => {
      over = true;
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", stop);
      window.removeEventListener("blur", stop);
      if (held.current === stop) held.current = null;
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", stop);
    window.addEventListener("blur", stop);
    held.current = stop;
    load().then((m) => {
      if (over) return;
      const moved = last as globalThis.MouseEvent | null;
      stop();
      start(m, tabId, press);
      if (moved) {
        const { buttons, clientX: x, clientY: y } = moved;
        window.dispatchEvent(
          new window.MouseEvent("mousemove", { buttons, clientX: x, clientY: y }),
        );
      }
    }, stop);
  };
  return { drag, onTabMouseDown };
}
