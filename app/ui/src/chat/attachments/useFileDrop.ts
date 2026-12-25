import { type RefObject, useEffect, useRef, useState } from "react";

export function useFileDrop(
  box: RefObject<HTMLElement | null>,
  onDrop: (paths: string[]) => void,
): boolean {
  const [over, setOver] = useState(false);
  const drop = useRef(onDrop);
  drop.current = onDrop;

  useEffect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    // The native positions are physical pixels.
    const inside = ({ x, y }: { x: number; y: number }) => {
      const r = box.current?.getBoundingClientRect();
      const s = window.devicePixelRatio || 1;
      return !!r && x / s >= r.left && x / s <= r.right && y / s >= r.top && y / s <= r.bottom;
    };
    // Loaded apart so the webview API stays out of the first chunk; outside the app shell it fails.
    import("@tauri-apps/api/webview")
      .then(({ getCurrentWebview }) =>
        getCurrentWebview().onDragDropEvent(({ payload: e }) => {
          if (e.type === "leave") return setOver(false);
          const hit = inside(e.position);
          if (e.type !== "drop") return setOver(hit);
          setOver(false);
          if (hit) drop.current(e.paths);
        }),
      )
      .then(
        (u) => {
          if (gone) u();
          else off = u;
        },
        () => {},
      );
    return () => {
      gone = true;
      off?.();
    };
  }, [box]);

  return over;
}
