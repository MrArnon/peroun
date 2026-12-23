import { createContext, type KeyboardEvent, useContext, useEffect, useState } from "react";
import { openPath, revealPath } from "../api";
import { Icon } from "../ui/icons";
import { cachedPath, parsePathRef, resolveCached } from "./links";

/** The session folder; paths link only when it is set and they resolve inside it. */
export const LinkRoot = createContext<string | undefined>(undefined);

function useResolved(cwd: string | undefined, path: string): string | null {
  const [abs, setAbs] = useState(() => (cwd && path ? (cachedPath(cwd, path) ?? null) : null));
  useEffect(() => {
    if (!cwd || !path) {
      setAbs(null);
      return;
    }
    let live = true;
    resolveCached(cwd, path).then((v) => {
      if (live) setAbs(v);
    });
    return () => {
      live = false;
    };
  }, [cwd, path]);
  return abs;
}

const ignore = () => {};

/** `text` as written; a link that opens it and a button that reveals it once it resolves. */
export function FileLink({ text }: { text: string }) {
  const cwd = useContext(LinkRoot);
  const { path, line } = parsePathRef(text);
  const abs = useResolved(cwd, path);
  if (!abs) return text;
  const open = () => {
    openPath(abs).catch(ignore);
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Enter") {
      e.preventDefault();
      open();
    }
  };
  return (
    <span className="file-ref">
      {/* An anchor would let the webview navigate; this one only calls the app. */}
      {/* biome-ignore lint/a11y/useSemanticElements: see above */}
      <span
        role="link"
        tabIndex={0}
        className="file-link"
        data-line={line ?? undefined}
        onClick={open}
        onKeyDown={onKey}
      >
        {text}
      </span>
      <button
        type="button"
        className="file-reveal"
        aria-label={`Reveal ${text}`}
        title="Show in folder"
        onClick={() => {
          revealPath(abs).catch(ignore);
        }}
      >
        <Icon name="folder" />
      </button>
    </span>
  );
}

export function useLinkable(text: string): boolean {
  const cwd = useContext(LinkRoot);
  return useResolved(cwd, parsePathRef(text).path) !== null;
}
