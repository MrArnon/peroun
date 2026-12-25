import {
  createContext,
  type KeyboardEvent,
  type MouseEvent,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { openPath, revealPath } from "../api";
import { currentPlatform } from "../keyboard";
import { Icon } from "../ui/icons";
import { linksOpenInViewer, OpenFileContext } from "../viewer/openFile";
import { cachedPath, forgetPath, onForget, parsePathRef, resolveCached } from "./links";

/** The session folder; paths link only when it is set and they resolve inside it. */
export const LinkRoot = createContext<string | undefined>(undefined);

function useResolved(cwd: string | undefined, path: string, epoch = ""): string | null {
  const [abs, setAbs] = useState(() => (cwd && path ? (cachedPath(cwd, path) ?? null) : null));
  const [gen, setGen] = useState(0);
  const seen = useRef({ epoch, gen });
  useEffect(() => {
    if (!cwd || !path) {
      setAbs(null);
      return;
    }
    const fresh = seen.current.epoch !== epoch || seen.current.gen !== gen;
    seen.current = { epoch, gen };
    let live = true;
    const off = onForget(cwd, path, () => {
      if (!live) return;
      setAbs(null);
      setGen((g) => g + 1);
    });
    resolveCached(cwd, path, fresh).then((v) => {
      if (live) setAbs(v);
    });
    return () => {
      live = false;
      off();
    };
  }, [cwd, path, epoch, gen]);
  return abs;
}

/** `text` as written; a link that opens it and a button that reveals it once it resolves. */
export function FileLink({ text, epoch }: { text: string; epoch?: string }) {
  const cwd = useContext(LinkRoot);
  const openFile = useContext(OpenFileContext);
  const { path, line } = parsePathRef(text);
  const abs = useResolved(cwd, path, epoch);
  if (!abs || !cwd) return text;
  const stale = () => forgetPath(cwd, path);
  // ⌘ on macOS, Ctrl elsewhere, keeps the default app.
  const open = (e: MouseEvent | KeyboardEvent) => {
    const held = currentPlatform() === "mac" ? e.metaKey : e.ctrlKey;
    if (openFile && !held && linksOpenInViewer()) openFile(abs, line === null ? {} : { line });
    else openPath(abs).catch(stale);
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Enter") {
      e.preventDefault();
      open(e);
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
          revealPath(abs).catch(stale);
        }}
      >
        <Icon name="folder" />
      </button>
    </span>
  );
}

/** `epoch` changes when the file may have appeared, for example when a tool finishes. */
export function useLinkable(text: string, epoch?: string): boolean {
  const cwd = useContext(LinkRoot);
  return useResolved(cwd, parsePathRef(text).path, epoch) !== null;
}
