import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { RefObject } from "react";

export function listenDrop(
  box: RefObject<HTMLElement | null>,
  setOver: (over: boolean) => void,
  onDrop: (paths: string[]) => void,
): Promise<() => void> {
  const inside = ({ x, y }: { x: number; y: number }) => {
    const r = box.current?.getBoundingClientRect();
    // CSS pixels, but device pixels on Windows.
    const s = (/Win/.test(navigator.userAgent) && window.devicePixelRatio) || 1;
    // A hidden composer measures zero by zero at the origin.
    return (
      !!r &&
      r.width > 0 &&
      r.height > 0 &&
      x / s >= r.left &&
      x / s <= r.right &&
      y / s >= r.top &&
      y / s <= r.bottom
    );
  };
  return getCurrentWebview().onDragDropEvent(({ payload: e }) => {
    if (e.type === "leave") return setOver(false);
    const hit = inside(e.position);
    if (e.type !== "drop") return setOver(hit);
    setOver(false);
    if (hit) onDrop(e.paths);
  });
}
