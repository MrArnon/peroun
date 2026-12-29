import { useEffect, useRef, useState } from "react";
import { type ViewerFile, viewerOpenDropped } from "../../api";
import { DROP_TO_OPEN } from "./limits";
import "./paneDrop.css";

export type PaneDropProps = {
  paneId: string;
  onOpen: (files: ViewerFile[], paneId: string) => void;
};

const hits = (el: Element, x: number, y: number) => {
  const r = el.getBoundingClientRect();
  return x >= r.left && x < r.right && y >= r.top && y < r.bottom;
};

export function PaneDropTarget({ paneId, onOpen }: PaneDropProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [over, setOver] = useState(false);
  const [notice, setNotice] = useState("");
  const open = useRef(onOpen);
  open.current = onOpen;

  useEffect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    // Positions are CSS pixels, but device pixels on Windows. A message box or a visible
    // terminal inside the pane keeps its drop.
    const inPane = (p: { x: number; y: number }) => {
      const pane = ref.current?.parentElement;
      const s = /Win/.test(navigator.userAgent) ? devicePixelRatio : 1;
      const [x, y] = [p.x / s, p.y / s];
      return (
        !!pane &&
        hits(pane, x, y) &&
        ![...pane.querySelectorAll(".composer-box, .terminal")].some((box) => hits(box, x, y))
      );
    };
    import("@tauri-apps/api/webview")
      .then((m) =>
        m.getCurrentWebview().onDragDropEvent(({ payload: e }) => {
          if (e.type === "leave") return setOver(false);
          const hit = inPane(e.position);
          if (e.type !== "drop") return setOver(hit);
          setOver(false);
          if (!hit) return;
          viewerOpenDropped(e.paths).then(
            ({ opened, folders, refused, more }) => {
              if (opened.length) open.current(opened, paneId);
              const n = opened.length;
              setNotice(
                [
                  more && `${n} of ${n + more} files opened`,
                  folders && "Folders open from the sidebar",
                  refused && "The file could not be read",
                ]
                  .filter(Boolean)
                  .join("\n"),
              );
            },
            (err) => setNotice(String(err)),
          );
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
  }, [paneId]);

  useEffect(() => {
    if (!notice) return;
    const t = setTimeout(() => setNotice(""), 6000);
    return () => clearTimeout(t);
  }, [notice]);

  return (
    <div ref={ref} className="pane-drop" data-over={over || undefined}>
      {over && <span aria-hidden="true">{DROP_TO_OPEN}</span>}
      <p role="status" className="pane-drop-notice">
        {notice}
      </p>
    </div>
  );
}

export default PaneDropTarget;
