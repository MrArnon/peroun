import { type MouseEvent, useEffect, useRef, useState } from "react";
import type { DragOptions, Gestures, TabDrag } from "./tabDrag";

let loaded: typeof import("./tabDrag") | null = null;

/** Tab dragging, whose gestures load after the first paint. */
export function useTabDrag(options: DragOptions) {
  const opts = useRef(options);
  opts.current = options;
  const [drag, setDrag] = useState<TabDrag | null>(null);
  const live = useRef<Gestures | null>(null);
  useEffect(() => {
    import("./tabDrag").then(
      (m) => {
        loaded = m;
      },
      () => {},
    );
    return () => live.current?.dispose();
  }, []);
  const onTabMouseDown = (tabId: string, e: MouseEvent) => {
    if (!loaded) return;
    live.current ??= loaded.gestures(opts, setDrag);
    live.current.onTabMouseDown(tabId, e);
  };
  return { drag, onTabMouseDown };
}
