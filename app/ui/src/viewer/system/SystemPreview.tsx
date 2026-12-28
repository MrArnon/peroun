import { useEffect, useRef, useState } from "react";
import { viewerSystemPreview } from "../viewerApi";
import type { SystemPreviewSlotProps } from "./SystemPreviewSlot";
import "./system.css";

type Shown =
  | { kind: "idle" }
  | { kind: "busy" }
  | { kind: "image"; url: string }
  | { kind: "failed"; line: string };

const IDLE: Shown = { kind: "idle" };
const NONE = "The system has no preview for this file";

function lineOf(e: unknown): string {
  if (typeof e === "string" && e) return e;
  if (e instanceof Error && e.message) return e.message;
  return NONE;
}

export function SystemPreview({ file }: SystemPreviewSlotProps) {
  const key = `${file.id}\n${file.modifiedMs}`;
  const [shown, setShown] = useState<Shown>(IDLE);
  const [shownFor, setShownFor] = useState(key);
  const current = useRef(key);
  const live = useRef(true);
  const button = useRef<HTMLButtonElement>(null);
  const figure = useRef<HTMLElement>(null);
  const handOver = useRef(false);
  current.current = key;

  // A reloaded file starts over; the old image's URL is revoked by the effect below.
  if (shownFor !== key) {
    setShownFor(key);
    setShown(IDLE);
  }

  const url = shown.kind === "image" ? shown.url : null;
  useEffect(() => {
    if (!url) return;
    if (handOver.current) figure.current?.focus();
    handOver.current = false;
    return () => URL.revokeObjectURL(url);
  }, [url]);

  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);

  const ask = () => {
    if (shown.kind === "busy") return;
    const asked = key;
    const still = () => live.current && current.current === asked;
    setShown({ kind: "busy" });
    viewerSystemPreview(file.id).then(
      (bytes) => {
        if (!still()) return;
        const active = document.activeElement;
        handOver.current = active === button.current || active === document.body;
        const blob = new Blob([bytes], { type: "image/png" });
        setShown({ kind: "image", url: URL.createObjectURL(blob) });
      },
      (e: unknown) => {
        if (still()) setShown({ kind: "failed", line: lineOf(e) });
      },
    );
  };

  if (shown.kind === "image") {
    return (
      <figure ref={figure} className="system-preview" tabIndex={-1}>
        <img className="system-preview-image" src={shown.url} alt={`Preview of ${file.name}`} />
        <figcaption className="viewer-notice">A still preview drawn by the system</figcaption>
      </figure>
    );
  }

  const busy = shown.kind === "busy";
  return (
    <div className="system-preview" aria-busy={busy}>
      <button
        ref={button}
        type="button"
        className="toolbar-button"
        aria-disabled={busy || undefined}
        onClick={ask}
      >
        Show a preview from the system
      </button>
      {shown.kind === "failed" ? (
        <p className="viewer-notice" role="status">
          {shown.line}
        </p>
      ) : null}
    </div>
  );
}

export default SystemPreview;
