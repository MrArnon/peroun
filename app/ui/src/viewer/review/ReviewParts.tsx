import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { Change, EditBase } from "../../api";
import { editorSave } from "../../editor/editorApi";
import { useModal } from "../../workspace/useModal";
import { viewerChangeRevert } from "../viewerApi";
import { CommentBox } from "./CommentBox";
import { CommentCard } from "./CommentCard";
import {
  CHANGE_MOVED,
  CHANGE_REJECTED,
  COMMENTS_MAX,
  FILE_CHANGED,
  REVIEW_TEXT_MAX,
  REVIEW_TOO_LONG,
} from "./limits";
import { ReviewBar } from "./ReviewBar";
import type { ReviewSlotProps } from "./ReviewSlot";
import { reviewText } from "./reviewText";
import { type ReviewComment, updateReview, useAnchors, useReview } from "./store";
import "./review.css";

type Asked = { count: number; answer: (yes: boolean) => void };

let serial = 0;
const COPY_FAILED = "Could not copy the review";
const tooBig = (text: string) => new TextEncoder().encode(text).length > REVIEW_TEXT_MAX;
const span = (from: number, to: number) =>
  from === to ? `line ${from}` : `lines ${from} to ${to}`;
const placeOf = (c: { side: string; to: number }) => `${c.side[0]}${c.to}`;

// The line a place sits under: the nearest row with its key around the place.
function rowNear(place: HTMLElement | undefined, key: string): HTMLElement | null {
  for (let at = place?.parentElement; at; at = at.parentElement) {
    const row = at.querySelector<HTMLElement>(`[data-rv="${key}"]`);
    if (row) return row;
  }
  return null;
}

function DiscardDialog({ count, answer }: Asked) {
  const ref = useRef<HTMLDivElement>(null);
  const title = useId();
  useModal(ref, () => answer(false));
  return createPortal(
    <div className="modal-backdrop">
      <div ref={ref} role="alertdialog" aria-modal="true" aria-labelledby={title} className="modal">
        <h2 id={title}>{count === 1 ? "Discard 1 comment?" : `Discard ${count} comments?`}</h2>
        <div className="modal-actions">
          <button
            type="button"
            className="dialog-button"
            data-autofocus
            onClick={() => answer(false)}
          >
            Cancel
          </button>
          <button
            type="button"
            className="dialog-button"
            data-variant="danger"
            onClick={() => answer(true)}
          >
            Discard
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}

export function ReviewParts(props: ReviewSlotProps) {
  const { file, model, lines, guard, onReload } = props;
  const id = file.id;
  const state = useReview(id);
  const anchors = useAnchors(id);
  const [asked, setAsked] = useState<Asked | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [undo, setUndo] = useState<{ before: string; base: EditBase } | null>(null);
  const { comments, draft } = state;

  const textOf = (side: string, from: number, to: number) => {
    const out: string[] = [];
    for (let n = from; n <= to; n++) {
      const text = side === "old" ? model?.old.get(n) : lines[n - 1];
      if (text != null) out.push(text);
    }
    return out;
  };
  const clear = () => updateReview(id, { comments: [], draft: null });

  // The tab's close asks first while there are comments.
  const some = comments.length > 0;
  useEffect(() => {
    guard(
      some
        ? () =>
            new Promise<boolean>((resolve) =>
              setAsked({
                count: comments.length,
                answer: (yes) => {
                  setAsked(null);
                  if (yes) clear();
                  resolve(yes);
                },
              }),
            )
        : null,
    );
  });
  useEffect(() => () => guard(null), [guard]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: each asked reject runs once
  useEffect(() => {
    const change = state.reject;
    if (!change) return;
    updateReview(id, { reject: null });
    if (props.baseHash) reject(change, props.baseHash);
    else updateReview(id, { pending: null });
  }, [state.reject]);

  function reject(change: Change, baseHash: string) {
    const { oldStart, newStart, fingerprint } = change;
    const cwd = file.repo?.cwd ?? props.cwd ?? "";
    viewerChangeRevert(id, cwd, { oldStart, newStart, fingerprint }, baseHash).then(
      (outcome) => {
        // Only a new reject replaces the Undo of an earlier one.
        if (outcome.kind === "reverted") setUndo({ before: outcome.before, base: outcome.base });
        if (outcome.kind === "refused") {
          updateReview(id, { pending: null });
          setStatus(outcome.line);
          return;
        }
        const said = { reverted: CHANGE_REJECTED, moved: CHANGE_MOVED, changed: FILE_CHANGED };
        updateReview(id, { pending: outcome.kind === "moved" ? null : "reload" });
        setStatus(said[outcome.kind]);
        onReload();
      },
      (e: unknown) => {
        updateReview(id, { pending: null });
        setStatus(String(e));
      },
    );
  }
  const undoReject = () => {
    if (!undo) return;
    setUndo(null);
    setStatus(null);
    editorSave(id, undo.before, undo.base.hash, props.ends).then(
      (outcome) => {
        if (outcome.kind === "conflict") setStatus(FILE_CHANGED);
        else if (outcome.kind !== "saved") {
          const first = outcome.kind === "invalid" ? outcome.problems[0] : undefined;
          setStatus(first ? `Not saved: ${first.message}` : "Not saved");
        }
        onReload();
      },
      (e: unknown) => setStatus(String(e)),
    );
  };

  // A closed box hands focus back to its line, so the keyboard keeps its place.
  const closeBox = (next: Parameters<typeof updateReview>[1]) => {
    const key = draft ? placeOf(draft) : null;
    const row = key ? rowNear(anchors.get(key), key) : null;
    updateReview(id, next);
    row?.focus({ preventScroll: true });
  };

  const add = (text: string) => {
    if (!draft) return;
    const { side, from, to } = draft;
    const next: ReviewComment[] = draft.id
      ? comments.map((c) => (c.id === draft.id ? { ...c, text } : c))
      : [...comments, { id: `c${++serial}`, side, from, to, text, quoted: textOf(side, from, to) }];
    closeBox({ comments: next, draft: null });
  };

  const card = (c: ReviewComment) => {
    const now = textOf(c.side, c.from, c.to);
    const changed = now.length !== c.quoted.length || now.some((t, i) => t !== c.quoted[i]);
    return (
      <CommentCard
        key={c.id}
        comment={c}
        name={span(c.from, c.to)}
        changed={changed}
        onEdit={() =>
          updateReview(id, { draft: { side: c.side, from: c.from, to: c.to, id: c.id } })
        }
        onDelete={() => updateReview(id, { comments: comments.filter((x) => x.id !== c.id) })}
      />
    );
  };
  const places = new Map<string, ReviewComment[]>();
  for (const c of comments) {
    if (c.id === draft?.id) continue;
    places.set(placeOf(c), [...(places.get(placeOf(c)) ?? []), c]);
  }
  const at = draft ? placeOf(draft) : null;
  if (at && !places.has(at)) places.set(at, []);
  // A place the view does not draw now, such as a hidden removed line, shows under the bar.
  const loose: ReactNode[] = [];
  const placed: ReactNode[] = [];
  for (const [key, list] of places) {
    const body = (
      <div key={key} className="review-place">
        {list.length > 0 ? <ul className="review-cards">{list.map(card)}</ul> : null}
        {draft && key === at ? (
          <CommentBox
            key={`${draft.side}${draft.from}-${draft.to}${draft.id}`}
            name={span(draft.from, draft.to)}
            text={comments.find((c) => c.id === draft.id)?.text ?? ""}
            editing={draft.id != null}
            room={draft.id != null || comments.length < COMMENTS_MAX}
            onAdd={add}
            onCancel={() => closeBox({ draft: null })}
          />
        ) : null}
      </div>
    );
    const el = anchors.get(key);
    if (el) placed.push(createPortal(body, el, key));
    else loose.push(body);
  }

  const copyText = () => reviewText(file.path, props.cwd ?? file.repo?.cwd ?? null, comments);
  const tooLong = some && tooBig(copyText());
  return (
    <>
      {some ? (
        <ReviewBar
          count={comments.length}
          tooLong={tooLong}
          sessions={() => props.reviewSessions(file.path)}
          onSend={(s) => {
            // Paths from the session's folder can make the text longer than the copy.
            const text = reviewText(file.path, s.cwd, comments);
            if (tooBig(text)) return setStatus(REVIEW_TOO_LONG);
            props.sendToSession(s.key, text);
            clear();
          }}
          onCopy={() => {
            const done = navigator.clipboard?.writeText(copyText());
            if (!done) setStatus(COPY_FAILED);
            else done.catch(() => setStatus(COPY_FAILED));
          }}
          onClear={clear}
        />
      ) : null}
      {status ? (
        <p className="code-summary review-status" role="status">
          {status}
          {undo ? (
            <button type="button" onClick={undoReject}>
              Undo
            </button>
          ) : null}
        </p>
      ) : null}
      {loose.length > 0 ? <div className="review-loose">{loose}</div> : null}
      {placed}
      {asked ? <DiscardDialog {...asked} /> : null}
    </>
  );
}

export default ReviewParts;
