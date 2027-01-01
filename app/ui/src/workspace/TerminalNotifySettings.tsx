// Settings → Notifications: agents in terminals and other terminals.
import { useEffect, useId, useRef, useState } from "react";
import { HunkView } from "../changes/HunkView";
import { visibleText } from "../changes/visible";
import type { Preview } from "../config/types";

// Loaded on use, so the wire that loads this module after the first paint preloads less.
const api = () => import("../agents/agentsApi");

const CODE_LINE =
  "This change makes the agent run code or skip prompts; you will be asked to confirm it in a system dialog:";

// The core's own reason when it gives one, else the plain line.
const reason = (e: unknown, plain: string) =>
  (e == null ? "" : e instanceof Error ? e.message : String(e)).trim() || plain;

type Ask = { on: boolean; preview: Preview; failed?: boolean };

export function TerminalNotifySettings() {
  const [state, setState] = useState<{ on: boolean; others: boolean } | null>(null);
  const [ask, setAsk] = useState<Ask | null>(null);
  const [busy, setBusy] = useState(false);
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const hint = useId();
  const main = useRef<HTMLInputElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    let live = true;
    api()
      .then((m) => m.notifyHooksState())
      .then(
        (s) => live && setState(s),
        (e) => {
          if (!live) return;
          setState({ on: false, others: false });
          setProblem(reason(e, "Peroun could not read the agent's settings."));
        },
      );
    return () => {
      live = false;
    };
  }, []);
  const shown = ask?.preview;
  useEffect(() => {
    if (shown) cancel.current?.focus();
  }, [shown]);
  if (!state) return null;

  const close = () => {
    setAsk(null);
    setProblem(null);
    main.current?.focus();
  };
  const review = (on: boolean) => {
    setProblem(null);
    setBusy(true);
    api()
      .then((m) => m.notifyHooksPreview(on))
      .then(
        (preview) => setAsk({ on, preview }),
        (e) => setProblem(reason(e, "Peroun could not prepare the change.")),
      )
      .finally(() => setBusy(false));
  };
  const apply = (a: Ask) => {
    if (a.failed) return review(a.on);
    const id = a.preview.previewId;
    if (id === null) return;
    setProblem(null);
    setBusy(true);
    api()
      .then((m) => m.notifyHooksApply(id))
      .then(
        () => {
          setState((s) => s && { ...s, on: a.on });
          close();
        },
        (e) => {
          setAsk({ ...a, failed: true });
          setProblem(reason(e, "Peroun could not save the change; nothing was written."));
        },
      )
      .finally(() => setBusy(false));
  };
  const others = (on: boolean) => {
    if (saving) return;
    setProblem(null);
    setSaving(true);
    api()
      .then((m) => m.notifyOthersSet(on))
      .then(
        () => setState((s) => s && { ...s, others: on }),
        (e) => setProblem(reason(e, "Peroun could not save this switch.")),
      )
      .finally(() => setSaving(false));
  };
  const p = ask?.preview;
  return (
    <>
      <label className="settings-check">
        <input
          type="checkbox"
          ref={main}
          checked={state.on}
          aria-disabled={busy || ask !== null}
          aria-describedby={hint}
          onChange={() => {
            if (!busy && !ask) review(!state.on);
          }}
        />
        Also notify for agent sessions in terminals
      </label>
      <p id={hint} className="settings-hint">
        Adds three entries to the agent's settings. A notice shows the terminal's title and its
        state, never what was said.
      </p>
      {ask && p && (
        <section aria-label="Review the change">
          <p>
            {ask.on ? "Adds" : "Removes"} these entries in <code>{visibleText(p.path)}</code>. A
            backup of the file is kept.
          </p>
          <HunkView hunks={p.diff.hunks} />
          {p.problems.map((x, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: problems are static per preview
            <p key={i} className="field-error">
              {visibleText(x.message)}
            </p>
          ))}
          {p.commands.length > 0 && (
            <>
              <p>{CODE_LINE}</p>
              <ul aria-label="Code changes">
                {p.commands.map((c, i) => (
                  // biome-ignore lint/suspicious/noArrayIndexKey: commands are static per preview
                  <li key={i}>
                    <code>{visibleText(c)}</code>
                  </li>
                ))}
              </ul>
            </>
          )}
          <div className="modal-actions">
            <button ref={cancel} type="button" className="dialog-button" onClick={close}>
              Cancel
            </button>
            <button
              type="button"
              className="dialog-button"
              data-variant="primary"
              disabled={!ask.failed && (p.problems.length > 0 || p.previewId === null)}
              aria-disabled={busy}
              onClick={() => {
                if (!busy) apply(ask);
              }}
            >
              {ask.failed ? "Review again" : ask.on ? "Add" : "Remove"}
            </button>
          </div>
        </section>
      )}
      <label className="settings-check">
        <input
          type="checkbox"
          checked={state.others}
          aria-disabled={saving}
          onChange={() => others(!state.others)}
        />
        Also from other terminals
      </label>
      {problem && (
        <p className="field-error" role="alert">
          {visibleText(problem)}
        </p>
      )}
    </>
  );
}

export default TerminalNotifySettings;
