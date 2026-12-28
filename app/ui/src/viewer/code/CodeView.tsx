import {
  type CSSProperties,
  Fragment,
  type KeyboardEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { Virtuoso, type VirtuosoHandle } from "react-virtuoso";
import type { TextContent } from "../../api";
import { isDirty, subscribeDirty } from "../../editor/dirty";
import { currentPlatform } from "../../keyboard";
import { reviewAsk, setReviewAsk } from "../review/guards";
import { REJECT_AGENT_BUSY, REJECT_UNSAVED } from "../review/limits";
import { ReviewSlot } from "../review/ReviewSlot";
import { reviewState } from "../review/store";
import { languageFor } from "../tokens/languages";
import { type Token, tokenize } from "../tokens/tokenize";
import type { KindViewProps, ViewerMode } from "../types";
import { viewerText } from "../viewerApi";
import "./code.css";
import "./changes/changes.css";
import { InlineDiff, inlineStarts } from "./changes/InlineDiff";
import { type DiffLayout, ModeSwitch } from "./changes/ModeSwitch";
import { buildModel, type RunRef, sideBlocks, sideRows } from "./changes/model";
import { SideBySide } from "./changes/SideBySide";
import { SummaryLine } from "./changes/SummaryLine";
import { useChanges } from "./changes/useChanges";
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
import { changeMarks, EndRow, type LineMark, LineRow, RemovedRow } from "./lines";
import { useReviewRows } from "./review";

const WRAP_KEY = "peroun.viewer.wrap";
const LAYOUT_KEY = "peroun.viewer.diffLayout";
const NO_MATCHES = { matches: [] as FindMatch[], capped: false };

type Doc = { lines: string[]; chars: number; crlf: boolean; lossy: boolean; hash: string | null };

function readDoc(content: TextContent): Doc {
  const text = content.text.replace(/\r\n/g, "\n");
  const lines = text.split("\n");
  if (lines.length > 1 && lines[lines.length - 1] === "") lines.pop();
  const lossy = content.encoding === "lossy";
  return { lines, chars: text.length, crlf: content.crlf, lossy, hash: content.hash ?? null };
}

function readWrap(): boolean {
  try {
    return localStorage.getItem(WRAP_KEY) === "true";
  } catch {
    return false;
  }
}

function readLayout(): DiffLayout {
  try {
    return localStorage.getItem(LAYOUT_KEY) === "side" ? "side" : "inline";
  } catch {
    return "inline";
  }
}

const store = (key: string, value: string) => {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Without storage the choice lasts until the view closes.
  }
};

const printableAscii = (key: string) => key.length === 1 && key >= " " && key <= "~";

// A Latin layout keeps its letter; any other layout falls back to the physical key.
const isLetter = (e: KeyboardEvent, letter: string) =>
  printableAscii(e.key) ? e.key.toLowerCase() === letter : e.code === `Key${letter.toUpperCase()}`;

const NO_SESSIONS = () => [];
const nothing = () => {};
const lineKey = (l: { op: string; oldNo?: number | null; newNo?: number | null }) =>
  l.op === "-" ? `o${l.oldNo}` : `n${l.newNo}`;

// The row a reveal scrolled to is drawn a little later in a long list.
function focusRow(root: HTMLElement | null, key: string, tries = 10) {
  const el = root?.querySelector<HTMLElement>(`[data-rv="${key}"]`);
  if (el) el.focus({ preventScroll: true });
  else if (tries > 0) requestAnimationFrame(() => focusRow(root, key, tries - 1));
  else root?.focus({ preventScroll: true });
}

export function CodeView(props: KindViewProps) {
  const { file, line, mode, opened, onTopLine } = props;
  // Both only grow, so the sum changes whenever either does.
  const [again, setAgain] = useState(0);
  const reloadKey = props.reloadKey + again;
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
  const [view, setView] = useState<ViewerMode>(mode);
  const [layout, setLayout] = useState(readLayout);
  const [whole, setWhole] = useState(false);
  const [hideRemoved, setHideRemoved] = useState(false);
  const inline = useRef<HTMLDivElement>(null);
  const side = useRef<VirtuosoHandle>(null);
  const cursor = useRef(-1);

  const focusView = useRef(false);
  const [unsaved, setUnsaved] = useState(() => isDirty(file.path));
  useEffect(() => {
    setUnsaved(isDirty(file.path));
    return subscribeDirty(() => setUnsaved(isDirty(file.path)));
  }, [file.path]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new open applies the mode again
  useEffect(() => setView(mode), [mode, opened]);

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

  const { full, short } = useChanges(file, reloadKey, view === "diff" && !whole);
  // A new file is shown as itself: nothing to compare it with.
  const untracked = full?.diff?.status === "untracked" && !full.reason;
  const overlay = full?.diff && !full.reason && !untracked ? full.diff : null;
  const model = useMemo(
    () => (overlay && doc ? buildModel(overlay, doc.lines.length) : null),
    [overlay, doc],
  );
  // Known from the diff alone, so both diffs show while the text is still on the way.
  const changed = overlay?.hunks.some((h) => h.lines.some((l) => l.op !== " ")) ?? false;
  const diffMode = view === "diff" && changed;
  const hunks = diffMode ? (whole ? overlay?.hunks : short?.diff?.hunks) : undefined;
  const rows = useMemo(
    () => (hunks && layout === "side" ? sideRows(hunks) : null),
    [hunks, layout],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: each is a new set of blocks
  useEffect(() => {
    cursor.current = -1;
  }, [model, diffMode, hunks, layout]);

  // "Show diff" leaves with its button, so focus moves to the checked view radio.
  useEffect(() => {
    if (!focusView.current || !diffMode) return;
    focusView.current = false;
    root.current
      ?.querySelector<HTMLInputElement>('[role="radiogroup"][aria-label="View"] input:checked')
      ?.focus();
  }, [diffMode]);

  const ready = doc != null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new open scrolls to the line again
  useEffect(() => {
    if (!ready || line == null) return;
    const index = Math.max(line - 1, 0);
    setTarget(index);
    list.current?.scrollToIndex({ index, align: "center" });
  }, [line, ready, opened]);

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

  const showDiff = () => {
    focusView.current = true;
    setView("diff");
  };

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
    setGoToOpen(false);
    focusRow(root.current, `n${index + 1}`);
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

  const pickLayout = (next: DiffLayout) => {
    setLayout(next);
    store(LAYOUT_KEY, next);
  };
  // Leaves the change a third of the way down, with what led to it above.
  const third = () => -Math.round((root.current?.clientHeight ?? 0) / 3);
  const stepChange = (by: 1 | -1) => {
    let count = 0;
    let reveal: (k: number) => void = () => {};
    if (!diffMode && model) {
      count = model.blocks.length;
      reveal = (k) => {
        const index = model.blocks[k];
        list.current?.scrollToIndex({ index, align: "start", offset: third() });
        const removed = hideRemoved ? undefined : model.removedAt.get(index)?.[0];
        const n = Math.min(index + 1, doc?.lines.length ?? 1);
        focusRow(root.current, removed ? `o${removed.oldNo}` : `n${n}`);
      };
    } else if (diffMode && rows) {
      const starts = sideBlocks(rows);
      count = starts.length;
      reveal = (k) => {
        side.current?.scrollToIndex({ index: starts[k], align: "start", offset: third() });
        const row = rows[starts[k]];
        const at = row?.kind === "pair" ? (row.right ?? row.left) : null;
        if (at) focusRow(root.current, lineKey(at));
      };
    } else if (diffMode) {
      const starts = inlineStarts(inline.current);
      count = starts.length;
      reveal = (k) => {
        const box = starts[k].closest("figure");
        if (box) box.scrollTop = starts[k].offsetTop - box.clientHeight / 3;
        starts[k].focus({ preventScroll: true });
      };
    }
    const next = cursor.current + by;
    if (next < 0 || next >= count) return;
    cursor.current = next;
    reveal(next);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "F7" && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      stepChange(e.shiftKey ? -1 : 1);
      return;
    }
    if (review.onKey(e, (l) => isLetter(e, l)) || diffMode) return;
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

  const [reviewing, setReviewing] = useState(() => reviewState(file.id).comments.length > 0);
  const refs = useMemo(
    () => new Map<string, RunRef>(model?.runs.map((r) => [r.ref.change.fingerprint, r.ref])),
    [model],
  );
  const heads = useMemo(() => {
    const out = new Map<string, RunRef>();
    for (const r of model?.runs ?? []) {
      const at =
        r.old != null && !hideRemoved ? `o${r.old}` : r.first != null ? `n${r.first}` : null;
      out.set(at ?? `e${r.at}`, r.ref);
    }
    return out;
  }, [model, hideRemoved]);
  // Tab lands on the target line, else the first change, else the first line.
  const first = useMemo(() => {
    if (diffMode && rows) {
      const pairs = rows.filter((r) => r.kind === "pair");
      const at = pairs.find((r) => r.ref) ?? pairs[0];
      const l = at?.right ?? at?.left;
      return l ? lineKey(l) : null;
    }
    if (diffMode) {
      const all = hunks?.flatMap((h) => h.lines) ?? [];
      const l = all.find((x) => x.op !== " ") ?? all[0];
      return l ? lineKey(l) : null;
    }
    if (target != null) return `n${target + 1}`;
    return [...heads.keys()].find((k) => k[0] !== "e") ?? "n1";
  }, [diffMode, rows, hunks, target, heads]);
  const review = useReviewRows({
    id: file.id,
    repo: file.repo,
    refs,
    first,
    doc,
    mode: diffMode ? layout : "file",
    rejectOff: props.agentBusy
      ? REJECT_AGENT_BUSY
      : unsaved
        ? REJECT_UNSAVED
        : doc?.hash
          ? null
          : "",
    onActive: () => setReviewing(true),
  });
  const tools = review.tools;
  // Another tab on the same file may hold the check; this one clears only its own.
  const asked = useRef<(() => Promise<boolean>) | null>(null);
  const guard = useCallback(
    (ask: (() => Promise<boolean>) | null) => {
      if (ask || reviewAsk(file.path) === asked.current) setReviewAsk(file.path, ask);
      asked.current = ask;
    },
    [file.path],
  );

  const notes = [
    doc?.crlf && "CRLF line ends",
    doc?.lossy && "Some characters could not be read",
    large && "Highlighting is off for large files",
    !large && language && longLines && "Long lines are not highlighted",
    diffMode && unsaved && "The diff shows the saved file",
  ].filter((note): note is string => typeof note === "string");
  const lineTokens = tokens && tokens.doc === doc ? tokens.lines : null;

  const lineCount = doc?.lines.length ?? 0;
  const row = (i: number) => {
    const removed = model?.removedAt.get(i);
    const above =
      removed && !hideRemoved
        ? removed.map((r) => {
            const k = `o${r.oldNo}`;
            const ref = model?.runOf.get(k) ?? null;
            return (
              <Fragment key={r.oldNo}>
                <RemovedRow
                  line={r}
                  attrs={tools.attrs(k, ref)}
                  extra={tools.extra(k, ref, heads.has(k))}
                />
                {tools.after(k)}
              </Fragment>
            );
          })
        : null;
    // A removal with its lines hidden keeps its buttons on the line it sat above.
    const end = heads.get(`e${i}`);
    if (i >= lineCount) {
      return (
        <>
          {above}
          <EndRow folded={hideRemoved} extra={end && tools.extra("", end, true)} />
        </>
      );
    }
    const k = `n${i + 1}`;
    const ref = model?.runOf.get(k) ?? null;
    const head = heads.get(k) ?? end;
    const text = doc?.lines[i] ?? "";
    const own = text.length <= LINE_MAX_CHARS ? lineTokens?.[i] : undefined;
    const kind = model?.kinds[i] ?? null;
    const hits = byLine.get(i) ?? [];
    const marks: LineMark[] =
      hits.length > 0
        ? hits.map(({ match, n }) => ({
            start: match.start,
            end: match.end,
            current: n === active,
          }))
        : changeMarks(model?.parts.get(i), text);
    return (
      <>
        {above}
        <LineRow
          number={i + 1}
          tokens={own ?? [{ text, type: null }]}
          marks={marks}
          target={i === target}
          change={
            model
              ? { kind, deletion: removed != null && kind !== "changed", folded: hideRemoved }
              : undefined
          }
          attrs={tools.attrs(k, ref)}
          extra={tools.extra(k, head ?? ref, head != null)}
        />
        {tools.after(k)}
      </>
    );
  };
  const total = lineCount + (model?.removedAt.has(lineCount) ? 1 : 0);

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
      onMouseOver={review.onMouseOver}
      onFocus={review.onFocus}
      onClick={review.onClick}
    >
      <div className="code-toolbar">
        {diffMode ? null : (
          <>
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
          </>
        )}
        {changed ? (
          <>
            <ModeSwitch
              mode={view}
              onMode={setView}
              layout={layout}
              onLayout={pickLayout}
              whole={whole}
              onWhole={setWhole}
            />
            {!diffMode && model && model.removed > 0 ? (
              <button
                type="button"
                aria-pressed={hideRemoved}
                onClick={() => setHideRemoved(!hideRemoved)}
              >
                Hide removed lines
              </button>
            ) : null}
            <button type="button" title="Shift+F7" onClick={() => stepChange(-1)}>
              Previous change
            </button>
            <button type="button" title="F7" onClick={() => stepChange(1)}>
              Next change
            </button>
            {refs.size > 0 ? (
              <button type="button" onClick={review.acceptAll}>
                Accept all
              </button>
            ) : null}
          </>
        ) : null}
      </div>
      <SummaryLine
        reason={full?.reason ?? null}
        counts={model}
        accepted={[review.count, refs.size]}
        onShowDiff={changed && !diffMode ? showDiff : null}
        untracked={untracked}
      />
      {reviewing ? (
        <ReviewSlot
          file={file}
          cwd={props.cwd}
          model={model}
          lines={doc?.lines ?? []}
          mode={diffMode ? (rows ? "side" : "inline") : "file"}
          agentBusy={props.agentBusy ?? false}
          editing={unsaved}
          baseHash={doc?.hash ?? null}
          ends={doc?.crlf ? "crlf" : "lf"}
          sendToSession={props.sendToSession ?? nothing}
          reviewSessions={props.reviewSessions ?? NO_SESSIONS}
          onReload={() => setAgain((n) => n + 1)}
          guard={guard}
        />
      ) : null}
      {notes.length > 0 ? (
        <div className="code-notes">
          {notes.map((note) => (
            <span key={note}>{note}</span>
          ))}
        </div>
      ) : null}
      {goToOpen && doc && !diffMode ? (
        <GoToLine count={doc.lines.length} onGo={goTo} onClose={closeGoTo} />
      ) : null}
      {findOpen && !diffMode ? (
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
      {diffMode ? (
        rows ? (
          <SideBySide rows={rows} listRef={side} tools={tools} />
        ) : hunks ? (
          <InlineDiff hunks={hunks} rootRef={inline} tools={tools} />
        ) : short?.reason ? (
          <p className="code-summary">{short.reason}</p>
        ) : null
      ) : doc ? (
        <div className="code-lines">
          <Virtuoso
            ref={list}
            totalCount={total}
            initialTopMostItemIndex={initialTop}
            itemContent={row}
            rangeChanged={onTopLine && ((range) => onTopLine(range.startIndex + 1))}
          />
        </div>
      ) : null}
    </div>
  );
}

export default CodeView;
