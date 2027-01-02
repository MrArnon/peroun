import { useEffect, useId, useRef, useState } from "react";
import { interruptedDismiss, profilesList, type SessionRow } from "../api";
import { type Key, same, setInterrupted, useInterrupted } from "../workspace/interruptedMarks";
import "./interrupted.css";

export type InterruptedLineProps = {
  /** A restored transcript tab gives only `id`, `title`, `cwd` and `agentSessionId`. */
  row: SessionRow;
  canResume: boolean;
  /** `profileId`: the record's connection, which the resume keeps. */
  onResume: (profileId?: string | null) => void | Promise<unknown>;
  onResumeAndFill: (text: string, profileId?: string | null) => void | Promise<unknown>;
};

const FILL = "Continue where you stopped.";

// The resumed chat opens in this pane; its message box takes the focus once shown.
const focusBox = (pane: Element | null | undefined, frames = 60) => {
  const box = pane?.querySelector<HTMLElement>('textarea[aria-label="Message"]');
  if (box && box.offsetParent !== null) box.focus();
  else if (frames > 0) requestAnimationFrame(() => focusBox(pane, frames - 1));
};

function dismissInterrupted(k: Key): void {
  setInterrupted((records) => records?.filter((r) => !same(r, k)));
  void interruptedDismiss(k.agentId, k.folder, k.agentSessionId).catch(() => {});
}

export function InterruptedLine({
  row,
  canResume,
  onResume,
  onResumeAndFill,
}: InterruptedLineProps) {
  const id = useId();
  const ref = useRef<HTMLDivElement>(null);
  const key = {
    agentId: row.agent ?? "claude-code",
    folder: row.cwd ?? "",
    agentSessionId: row.agentSessionId ?? row.id,
  };
  const record = useInterrupted(key);
  const profileId = record?.profileId ?? null;
  const [deleted, setDeleted] = useState(false);
  const [error, setError] = useState("");
  const busy = useRef(false);
  useEffect(() => {
    setDeleted(false);
    if (profileId === null) return;
    let on = true;
    profilesList().then(
      (list) => on && setDeleted(!list.some((p) => p.id === profileId)),
      () => {},
    );
    return () => {
      on = false;
    };
  }, [profileId]);
  if (!record) return null;
  const why = canResume
    ? deleted
      ? "This connection was deleted"
      : null
    : "This agent cannot resume a session";
  // The focus target is found before the line goes away.
  const done = (then: () => void) => {
    dismissInterrupted(key);
    setTimeout(then);
  };
  const keep = profileId === null ? [] : [profileId];
  // The record goes only once the start answers; a refused start keeps it with the error.
  const resume = (run: () => ReturnType<InterruptedLineProps["onResume"]>) =>
    why
      ? undefined
      : () => {
          if (busy.current) return;
          const pane = ref.current?.closest("[data-pane-id]");
          const started = () => done(() => focusBox(pane));
          const failed = (e: unknown) => {
            busy.current = false;
            setError(e instanceof Error ? e.message : String(e));
          };
          setError("");
          try {
            const answer = run();
            if (!answer) return started();
            busy.current = true;
            answer.then(started, failed);
          } catch (e) {
            failed(e);
          }
        };
  const dismiss = () => {
    const to = ref.current?.nextElementSibling?.querySelector<HTMLElement>("button");
    done(() => to?.focus());
  };
  return (
    <div ref={ref} role="status" className="interrupted-line">
      <span>
        {record.quit ? "Interrupted when Peroun quit" : "Interrupted: Peroun stopped unexpectedly"}
      </span>
      {why ? (
        <span id={id} hidden>
          {why}
        </span>
      ) : null}
      {(["Resume", "Resume and continue"] as const).map((name) => (
        <button
          key={name}
          type="button"
          aria-disabled={why ? "true" : undefined}
          aria-describedby={why ? id : undefined}
          title={why ?? undefined}
          onClick={resume(
            name === "Resume" ? () => onResume(...keep) : () => onResumeAndFill(FILL, ...keep),
          )}
        >
          {name}
        </button>
      ))}
      <button type="button" onClick={dismiss}>
        Dismiss
      </button>
      {error ? <span style={{ flexBasis: "100%" }}>{error}</span> : null}
    </div>
  );
}

export default InterruptedLine;
