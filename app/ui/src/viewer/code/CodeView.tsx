import {
  type CSSProperties,
  type KeyboardEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { Virtuoso, type VirtuosoHandle } from "react-virtuoso";
import type { TextContent } from "../../api";
import { currentPlatform } from "../../keyboard";
import { languageFor } from "../tokens/languages";
import { type Token, tokenize } from "../tokens/tokenize";
import type { KindViewProps } from "../types";
import { viewerText } from "../viewerApi";
import "./code.css";
import { FindBar } from "./FindBar";
import {
  FIND_CAP,
  type FindMatch,
  findAll,
  HIGHLIGHT_MAX_BYTES,
  HIGHLIGHT_MAX_LINES,
  LINE_MAX_CHARS,
} from "./find";
import { GoToLine } from "./GoToLine";
import { type LineMark, LineRow } from "./lines";

const WRAP_KEY = "peroun.viewer.wrap";
const NO_MATCHES = { matches: [] as FindMatch[], capped: false };

type Doc = { lines: string[]; chars: number; crlf: boolean; lossy: boolean };

function readDoc(content: TextContent): Doc {
  const text = content.text.replace(/\r\n/g, "\n");
  const lines = text.split("\n");
  if (lines.length > 1 && lines[lines.length - 1] === "") lines.pop();
  return { lines, chars: text.length, crlf: content.crlf, lossy: content.encoding === "lossy" };
}

function readWrap(): boolean {
  try {
    return localStorage.getItem(WRAP_KEY) === "true";
  } catch {
    return false;
  }
}

const printableAscii = (key: string) => key.length === 1 && key >= " " && key <= "~";

// A Latin layout keeps its letter; any other layout falls back to the physical key.
const isLetter = (e: KeyboardEvent, letter: string) =>
  printableAscii(e.key) ? e.key.toLowerCase() === letter : e.code === `Key${letter.toUpperCase()}`;

export function CodeView({ file, line, reloadKey }: KindViewProps) {
  const [doc, setDoc] = useState<Doc | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tokens, setTokens] = useState<{ doc: Doc; lines: Token[][] } | null>(null);
  const [wrap, setWrap] = useState(readWrap);
  const [target, setTarget] = useState<number | null>(null);
  const [goToOpen, setGoToOpen] = useState(false);
  const [findOpen, setFindOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [matchCase, setMatchCase] = useState(false);
  const [current, setCurrent] = useState(0);
  const [initialTop] = useState(() => (line ? { index: line - 1, align: "center" as const } : 0));
  const list = useRef<VirtuosoHandle>(null);
  const root = useRef<HTMLDivElement>(null);
  const findButton = useRef<HTMLButtonElement>(null);
  const returnFocus = useRef<HTMLElement | null>(null);
  const follow = useRef(false);
  const platform = currentPlatform();

  // biome-ignore lint/correctness/useExhaustiveDependencies: `reloadKey` is the trigger
  useEffect(() => {
    let live = true;
    viewerText(file.id).then(
      (content) => {
        if (!live) return;
        setDoc(readDoc(content));
        setError(null);
      },
      (e) => {
        if (live) setError(String(e));
      },
    );
    return () => {
      live = false;
    };
  }, [file.id, reloadKey]);

  const large =
    doc != null &&
    (doc.lines.length > HIGHLIGHT_MAX_LINES ||
      Math.max(doc.chars, file.bytes) > HIGHLIGHT_MAX_BYTES);
  const language = doc ? languageFor(file.language, doc.lines[0]) : null;
  const longLines = useMemo(
    () => doc?.lines.some((l) => l.length > LINE_MAX_CHARS) ?? false,
    [doc],
  );

  useEffect(() => {
    if (!doc || large || !language) return;
    let live = true;
    const text = doc.lines.map((l) => (l.length > LINE_MAX_CHARS ? "" : l)).join("\n");
    tokenize(text, language).then((lines) => {
      if (live) setTokens({ doc, lines });
    });
    return () => {
      live = false;
    };
  }, [doc, large, language]);

  const ready = doc != null;
  useEffect(() => {
    if (!ready || line == null) return;
    const index = Math.max(line - 1, 0);
    setTarget(index);
    list.current?.scrollToIndex({ index, align: "center" });
  }, [line, ready]);

  const found = useMemo(
    () => (findOpen && doc ? findAll(doc.lines, query, matchCase, FIND_CAP) : NO_MATCHES),
    [findOpen, doc, query, matchCase],
  );
  const count = found.matches.length;
  const active = Math.min(current, Math.max(count - 1, 0));
  const byLine = useMemo(() => {
    const map = new Map<number, { match: FindMatch; n: number }[]>();
    found.matches.forEach((match, n) => {
      const row = map.get(match.line);
      if (row) row.push({ match, n });
      else map.set(match.line, [{ match, n }]);
    });
    return map;
  }, [found]);

  useEffect(() => {
    if (!follow.current) return;
    follow.current = false;
    const match = found.matches[active];
    if (match) list.current?.scrollToIndex({ index: match.line, align: "center" });
  }, [found, active]);

  const remember = () => {
    const focused = document.activeElement;
    returnFocus.current =
      focused instanceof HTMLElement && root.current?.contains(focused) ? focused : null;
  };
  const restoreFocus = (fallback: HTMLElement | null) => {
    const back = returnFocus.current?.isConnected ? returnFocus.current : fallback;
    back?.focus();
  };

  const toggleWrap = () => {
    const next = !wrap;
    setWrap(next);
    try {
      localStorage.setItem(WRAP_KEY, String(next));
    } catch {
      // Without storage the choice lasts until the view closes.
    }
  };
  const openGoTo = () => {
    if (!goToOpen) remember();
    setGoToOpen(true);
  };
  const closeGoTo = () => {
    setGoToOpen(false);
    restoreFocus(root.current);
  };
  const goTo = (index: number) => {
    setTarget(index);
    list.current?.scrollToIndex({ index, align: "center" });
    closeGoTo();
  };
  const openFind = () => {
    if (findOpen) {
      root.current?.querySelector<HTMLInputElement>(".code-find input")?.focus();
      return;
    }
    remember();
    follow.current = true;
    setFindOpen(true);
  };
  const closeFind = () => {
    setFindOpen(false);
    restoreFocus(findButton.current);
  };
  const search = (nextQuery: string, nextCase: boolean) => {
    follow.current = true;
    setQuery(nextQuery);
    setMatchCase(nextCase);
    setCurrent(0);
  };
  const step = (by: 1 | -1) => {
    if (count === 0) return;
    const next = (active + by + count) % count;
    setCurrent(next);
    list.current?.scrollToIndex({ index: found.matches[next].line, align: "center" });
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const primary = platform === "mac" ? e.metaKey : e.ctrlKey;
    const other = platform === "mac" ? e.ctrlKey : e.metaKey;
    if (e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && isLetter(e, "g")) {
      e.preventDefault();
      openGoTo();
    } else if (primary && !other && !e.altKey && !e.shiftKey && isLetter(e, "f")) {
      e.preventDefault();
      openFind();
    } else if (e.altKey && !e.ctrlKey && !e.metaKey && e.code === "KeyZ") {
      // Option+Z types a character on macOS, so the physical key decides.
      if (e.target instanceof HTMLInputElement) return;
      e.preventDefault();
      toggleWrap();
    }
  };

  const notes = [
    doc?.crlf && "CRLF line ends",
    doc?.lossy && "Some characters could not be read",
    large && "Highlighting is off for large files",
    !large && language && longLines && "Long lines are not highlighted",
  ].filter((note): note is string => typeof note === "string");
  const lineTokens = tokens && tokens.doc === doc ? tokens.lines : null;

  const row = (i: number) => {
    const text = doc?.lines[i] ?? "";
    const own = text.length <= LINE_MAX_CHARS ? lineTokens?.[i] : undefined;
    const marks: LineMark[] = (byLine.get(i) ?? []).map(({ match, n }) => ({
      start: match.start,
      end: match.end,
      current: n === active,
    }));
    return (
      <LineRow
        number={i + 1}
        tokens={own ?? [{ text, type: null }]}
        marks={marks}
        target={i === target}
      />
    );
  };

  const digits = String(doc?.lines.length ?? 1).length;
  const style = { "--gutter-digits": `${digits}ch` } as CSSProperties;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: view-level shortcuts
    <div
      ref={root}
      className="code-view"
      data-wrap={wrap ? "" : undefined}
      style={style}
      tabIndex={-1}
      onKeyDown={onKeyDown}
    >
      <div className="code-toolbar">
        <button type="button" aria-pressed={wrap} title="Alt+Z" onClick={toggleWrap}>
          Wrap lines
        </button>
        <button type="button" title="Ctrl+G" onClick={openGoTo}>
          Go to line
        </button>
        <button
          ref={findButton}
          type="button"
          title={platform === "mac" ? "⌘F" : "Ctrl+F"}
          onClick={openFind}
        >
          Find
        </button>
      </div>
      {notes.length > 0 ? (
        <div className="code-notes">
          {notes.map((note) => (
            <span key={note}>{note}</span>
          ))}
        </div>
      ) : null}
      {goToOpen && doc ? (
        <GoToLine count={doc.lines.length} onGo={goTo} onClose={closeGoTo} />
      ) : null}
      {findOpen ? (
        <FindBar
          query={query}
          matchCase={matchCase}
          count={count}
          capped={found.capped}
          current={active}
          onQuery={(q) => search(q, matchCase)}
          onMatchCase={(on) => search(query, on)}
          onStep={step}
          onClose={closeFind}
        />
      ) : null}
      {error ? (
        <p className="code-error" role="alert">
          {error}
        </p>
      ) : null}
      {doc ? (
        <div className="code-lines">
          <Virtuoso
            ref={list}
            totalCount={doc.lines.length}
            initialTopMostItemIndex={initialTop}
            itemContent={row}
          />
        </div>
      ) : null}
    </div>
  );
}

export default CodeView;
