import {
  createContext,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { openPath, resolvePath, revealPath } from "../api";
import { currentPlatform } from "../keyboard";
import { Icon } from "../ui/icons";
import { linksOpenInViewer, OpenFileContext } from "../viewer/openFile";

export type PathRef = { path: string; line: number | null };

export function parsePathRef(text: string): PathRef {
  const m = /^(.+?):(\d+)(?::\d+)?$/.exec(text);
  return m ? { path: m[1], line: Number(m[2]) } : { path: text, line: null };
}

export const MAX_LINKS_PER_MESSAGE = 50;
const MAX_TOKEN = 1024;
const LEAD = /^[("'`[<{]+/;
const TRAIL = /[.,;:!?)\]}"'`>]+$/;
const SCHEME = /^[a-z][a-z0-9+.-]+:/i;
const EXTENSION = /[^/\\.]\.[a-z][a-z0-9_-]{0,9}$/i;
const UNSAFE = /[*?|<>"]/;
export const FILE_URL = /^file:\/\//i;

export type PathToken = { start: number; end: number; text: string };

function pathLike(token: string): boolean {
  if (token.length > MAX_TOKEN || UNSAFE.test(token) || !/[a-z]/i.test(token)) return false;
  const { path } = parsePathRef(token);
  if (
    !FILE_URL.test(token) &&
    (SCHEME.test(path) || token.startsWith("www.") || /\/\/|^\\\\/.test(token))
  ) {
    return false;
  }
  if (token.indexOf("@") > 0) return false;
  return path.includes("/") || path.includes("\\") || EXTENSION.test(path);
}

/** Path-like words and `file:` URLs as written; the URLs are decoded where they are shown. */
export function linkSpans(text: string): PathToken[] {
  const out: PathToken[] = [];
  for (const m of text.matchAll(/\S+/g)) {
    const raw = m[0];
    const lead = LEAD.exec(raw)?.[0].length ?? 0;
    const token = raw.slice(lead).replace(TRAIL, "");
    if (token && pathLike(token)) {
      const start = (m.index ?? 0) + lead;
      out.push({ start, end: start + token.length, text: token });
    }
  }
  return out;
}

const MAX_CACHED = 2000;
const NULL_TTL_MS = 5000;
const PARALLEL = 4;
type Entry = { abs: string | null; at: number };
const settled = new Map<string, Entry>();
const inflight = new Map<string, Promise<string | null>>();
const forgetters = new Map<string, Set<() => void>>();
const waiting: (() => void)[] = [];
let running = 0;

const cacheKey = (cwd: string, path: string) => `${cwd}\u0000${path}`;

function lookup(key: string): string | null | undefined {
  const hit = settled.get(key);
  if (!hit) return undefined;
  if (hit.abs === null && Date.now() - hit.at > NULL_TTL_MS) {
    settled.delete(key);
    return undefined;
  }
  return hit.abs;
}

export function cachedPath(cwd: string, path: string): string | null | undefined {
  return lookup(cacheKey(cwd, path));
}

function store(key: string, abs: string | null) {
  if (abs === null && settled.get(key)?.abs) return;
  settled.delete(key);
  if (settled.size >= MAX_CACHED) settled.delete(settled.keys().next().value as string);
  settled.set(key, { abs, at: Date.now() });
}

/** Drops what is known about the path, so every link showing it resolves again. */
export function forgetPath(cwd: string, path: string) {
  const key = cacheKey(cwd, path);
  settled.delete(key);
  for (const cb of forgetters.get(key) ?? []) cb();
}

export function onForget(cwd: string, path: string, cb: () => void): () => void {
  const key = cacheKey(cwd, path);
  const set = forgetters.get(key) ?? new Set();
  set.add(cb);
  forgetters.set(key, set);
  return () => {
    set.delete(cb);
    if (set.size === 0) forgetters.delete(key);
  };
}

function next() {
  if (running >= PARALLEL) return;
  const job = waiting.shift();
  if (job) {
    running++;
    job();
  }
}

/**
 * Resolves (cwd, path) a few calls at a time. Found paths are kept; misses only briefly, and
 * `fresh` skips a remembered miss, for a file that may have just been written.
 */
export function resolveCached(cwd: string, path: string, fresh = false): Promise<string | null> {
  const key = cacheKey(cwd, path);
  const hit = lookup(key);
  if (hit || (hit === null && !fresh)) return Promise.resolve(hit);
  const pending = inflight.get(key);
  if (pending && !fresh) return pending;
  const p = new Promise<string | null>((done) => {
    waiting.push(() => {
      Promise.resolve()
        .then(() => resolvePath(cwd, path))
        .then(
          (abs) => {
            store(key, abs);
            return abs;
          },
          () => null,
        )
        .then((abs) => {
          if (inflight.get(key) === p) inflight.delete(key);
          running--;
          next();
          done(abs);
        });
    });
    next();
  });
  inflight.set(key, p);
  return p;
}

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

type Props = { text: string; path?: string; children?: ReactNode; epoch?: string };

/**
 * `children`, else `text` as written; a link that opens `path` (else `text`) and a button that
 * reveals it, once it resolves.
 */
export function FileLink({ text, path: target, children = text, epoch }: Props) {
  const cwd = useContext(LinkRoot);
  const openFile = useContext(OpenFileContext);
  const { path, line } = parsePathRef(target ?? text);
  const abs = useResolved(cwd, path, epoch);
  const [menu, setMenu] = useState<ReactNode>();
  const keyAt = useRef(-1e9);
  if (!abs || !cwd) return children;
  const stale = () => forgetPath(cwd, path);
  // ⌘ on macOS, Ctrl elsewhere, keeps the default app.
  const open = (e: MouseEvent | KeyboardEvent) => {
    const held = currentPlatform() === "mac" ? e.metaKey : e.ctrlKey;
    if (openFile && !held && linksOpenInViewer()) openFile(abs, line === null ? {} : { line });
    else openPath(abs).catch(stale);
  };
  // The menu's code loads on its first use.
  const showMenu = (e: MouseEvent | KeyboardEvent) => {
    e.preventDefault();
    const at = e.currentTarget as HTMLElement;
    const point = "clientX" in e ? e : null;
    import("../ui/openWith").then((m) => setMenu(m.linkMenu(at, point, abs, line, openFile)));
  };
  // A webview may follow the menu key with its own contextmenu event; that one is the same ask.
  const onContextMenu = (e: MouseEvent) => {
    if (performance.now() - keyAt.current > 500) return showMenu(e);
    keyAt.current = -1e9;
    e.preventDefault();
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
      keyAt.current = performance.now();
      showMenu(e);
    } else if (e.key === "Enter") {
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
        onContextMenu={onContextMenu}
      >
        {children}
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
      {menu}
    </span>
  );
}

/** `epoch` changes when the file may have appeared, for example when a tool finishes. */
export function useLinkable(text: string, epoch?: string): boolean {
  const cwd = useContext(LinkRoot);
  return useResolved(cwd, parsePathRef(text).path, epoch) !== null;
}
