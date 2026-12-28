import {
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
  useEffect,
  useMemo,
  useState,
} from "react";
import { acceptKey, isAccepted, setAccepted, useAccepts } from "../review/accepts";
import { COMMENTS_MAX } from "../review/limits";
import { anchorRef, reviewState, type Side, updateReview, useReview } from "../review/store";
import type { RunRef } from "./changes/model";

export type RowAttrs = {
  "data-rv": string;
  "data-fp"?: string;
  tabIndex: 0 | -1;
  className: string;
};
export type RowTools = {
  attrs(key: string, ref: RunRef | null): RowAttrs;
  extra(key: string, ref: RunRef | null, head: boolean): ReactNode;
  after(key: string): ReactNode;
};

type Options = {
  id: string;
  repo: { cwd: string; path: string } | null | undefined;
  // every change of the file, by fingerprint
  refs: Map<string, RunRef>;
  // why Reject is off; "" when it is off without a reason
  rejectOff: string | null;
  // the line Tab lands on until one is focused
  first: string | null;
  // the text shown; a new one ends a reject's wait for its reload
  doc: unknown;
  // the view shown; a new one drops the focused line
  mode: string;
  onActive: () => void;
};

const REJECTING = "Rejecting the change";

const parse = (key: string): [Side, number] => [
  key[0] === "o" ? "old" : "new",
  Number(key.slice(1)),
];
const lineOf = (el: EventTarget) => (el as Element).closest?.("[data-rv]") ?? null;

/** The comment and change controls of each line, shared by the file view and both diffs. */
export function useReviewRows({ id, repo, refs, first, doc, mode, onActive, ...o }: Options) {
  const state = useReview(id);
  useAccepts();
  const [hot, setHot] = useState<string | null>(null);
  const [stop, setStop] = useState<string | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new view starts from its first line
  useEffect(() => setStop(null), [mode]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new text is the trigger
  useEffect(() => {
    if (reviewState(id).pending === "reload") updateReview(id, { pending: null });
  }, [doc]);
  const rejectOff = o.rejectOff ?? (state.pending ? REJECTING : null);
  const [sel, setSel] = useState<{ side: Side; a: number; b: number } | null>(null);
  const mark = acceptKey(repo);
  const full = state.comments.length >= COMMENTS_MAX;

  const marked = useMemo(() => {
    const out = new Set<string>();
    for (const c of state.comments)
      for (let n = c.from; n <= c.to; n++) out.add(`${c.side[0]}${n}`);
    return out;
  }, [state.comments]);
  const places = useMemo(() => {
    const out = new Set(state.comments.map((c) => `${c.side[0]}${c.to}`));
    if (state.draft) out.add(`${state.draft.side[0]}${state.draft.to}`);
    return out;
  }, [state.comments, state.draft]);

  const inSel = (key: string) => {
    const [side, n] = parse(key);
    return sel?.side === side && n >= Math.min(sel.a, sel.b) && n <= Math.max(sel.a, sel.b);
  };
  const selEnd = sel ? `${sel.side[0]}${Math.max(sel.a, sel.b)}` : null;

  const comment = (key: string) => {
    if (full) return;
    const [side, n] = parse(key);
    const range = sel && inSel(key) ? [Math.min(sel.a, sel.b), Math.max(sel.a, sel.b)] : [n, n];
    setSel(null);
    updateReview(id, { draft: { side, from: range[0], to: range[1], id: null } });
    onActive();
  };
  const accept = (refs: RunRef[], on: boolean) => {
    setAccepted(
      mark,
      refs.map((r) => r.change.fingerprint),
      on,
    );
    onActive();
  };
  const reject = (ref: RunRef) => {
    if (rejectOff != null) return;
    updateReview(id, { reject: ref.change, pending: "answer" });
    onActive();
  };
  const accepted = (ref: RunRef | null) => ref != null && isAccepted(mark, ref.change.fingerprint);

  const tools: RowTools = {
    attrs: (key, ref) => ({
      "data-rv": key,
      "data-fp": ref?.change.fingerprint,
      tabIndex: key === (stop ?? first) ? 0 : -1,
      className: `${accepted(ref) ? " accepted" : ""}${inSel(key) ? " code-selected" : ""}`,
    }),
    extra: (key, ref, head) => {
      const on = accepted(ref);
      const name = ref ? `change at ${ref.label}` : "";
      return (
        <>
          {marked.has(key) ? <span className="code-speech" aria-hidden="true" /> : null}
          {key === hot || key === selEnd ? (
            <button
              type="button"
              className="code-note-button"
              aria-label={`Comment on ${inSel(key) && sel ? `lines ${Math.min(sel.a, sel.b)} to ${Math.max(sel.a, sel.b)}` : `line ${parse(key)[1]}`}`}
              title={full ? `At most ${COMMENTS_MAX} comments` : "Comment (C)"}
              disabled={full}
              onClick={() => comment(key)}
            >
              +
            </button>
          ) : null}
          {on && head ? (
            <>
              <span className="code-check" aria-hidden="true">
                ✓
              </span>
              <span className="visually-hidden">accepted</span>
            </>
          ) : null}
          {ref && head ? (
            <span className="code-run-actions">
              <button
                type="button"
                aria-label={`${on ? "Undo accept" : "Accept"} ${name}`}
                title="A"
                onClick={() => accept([ref], !on)}
              >
                {on ? "Undo accept" : "Accept"}
              </button>
              <button
                type="button"
                aria-label={`Reject ${name}`}
                title={rejectOff == null ? "R" : rejectOff || undefined}
                disabled={rejectOff != null}
                onClick={() => reject(ref)}
              >
                Reject
              </button>
            </span>
          ) : null}
        </>
      );
    },
    after: (key) =>
      places.has(key) ? <div className="code-review-place" ref={anchorRef(id, key)} /> : null,
  };

  const onMouseOver = (e: { target: EventTarget }) => {
    const key = lineOf(e.target)?.getAttribute("data-rv");
    if (key) setHot(key);
  };
  const onFocus = (e: { target: EventTarget }) => {
    onMouseOver(e);
    const key = (e.target as Element).getAttribute?.("data-rv");
    if (key) setStop(key);
  };
  const onClick = (e: MouseEvent) => {
    const at = (e.target as Element).closest?.(".code-gutter, .diff-gutter");
    const key = at && lineOf(at)?.getAttribute("data-rv");
    if (!key) return;
    const [side, n] = parse(key);
    setHot(key);
    setSel(e.shiftKey && sel?.side === side ? { ...sel, b: n } : { side, a: n, b: n });
  };
  // Arrows move between lines, with Shift they extend the selection.
  const step = (e: KeyboardEvent, from: string): boolean => {
    const all = [...e.currentTarget.querySelectorAll<HTMLElement>("[data-rv]")];
    const next = all[all.indexOf(e.target as HTMLElement) + (e.key === "ArrowDown" ? 1 : -1)];
    const to = next?.getAttribute("data-rv");
    // Past the rows drawn now the list scrolls as usual.
    if (!next || !to) return false;
    next.focus();
    const [side, n] = parse(to);
    const [was, m] = parse(from);
    if (!e.shiftKey) setSel(null);
    else if (sel?.side === side) setSel({ ...sel, b: n });
    else setSel(was === side ? { side, a: m, b: n } : null);
    return true;
  };
  // On a focused line: C comments, A accepts, R rejects the change there.
  const onKey = (e: KeyboardEvent, letter: (l: string) => boolean): boolean => {
    const key = (e.target as Element).getAttribute?.("data-rv");
    if (!key || e.ctrlKey || e.metaKey || e.altKey) return false;
    const fp = (e.target as Element).getAttribute("data-fp");
    const ref = fp ? (refs.get(fp) ?? null) : null;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (!step(e, key)) return false;
    } else if (letter("c")) comment(key);
    else if (letter("a") && ref) accept([ref], true);
    else if (letter("r") && ref) reject(ref);
    else return false;
    e.preventDefault();
    return true;
  };
  const acceptAll = () => accept([...refs.values()], true);
  const count = [...refs.values()].filter(accepted).length;

  return { tools, onMouseOver, onFocus, onClick, onKey, acceptAll, count };
}
