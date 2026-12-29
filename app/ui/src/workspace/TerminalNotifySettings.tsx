// Settings → Notifications: agents in terminals and other terminals.
import { useEffect, useId, useState } from "react";
import {
  notifyHooksApply,
  notifyHooksPreview,
  notifyHooksState,
  notifyOthersSet,
} from "../agents/agentsApi";
import { HunkView } from "../changes/HunkView";
import { visibleText } from "../changes/visible";
import type { Preview } from "../config/types";

type Ask = { on: boolean; preview: Preview };

export function TerminalNotifySettings() {
  const [state, setState] = useState<{ on: boolean; others: boolean } | null>(null);
  const [ask, setAsk] = useState<Ask | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const hint = useId();
  useEffect(() => {
    let live = true;
    notifyHooksState().then(
      (s) => live && setState(s),
      () => {
        if (!live) return;
        setState({ on: false, others: false });
        setProblem("Peroun could not read the agent's settings.");
      },
    );
    return () => {
      live = false;
    };
  }, []);
  if (!state) return null;

  const review = (on: boolean) => {
    setProblem(null);
    setBusy(true);
    notifyHooksPreview(on)
      .then(
        (preview) => setAsk({ on, preview }),
        () => setProblem("Peroun could not prepare the change."),
      )
      .finally(() => setBusy(false));
  };
  const apply = (a: Ask) => {
    if (a.preview.previewId === null) return;
    setBusy(true);
    notifyHooksApply(a.preview.previewId)
      .then(
        () => {
          setState((s) => s && { ...s, on: a.on });
          setAsk(null);
        },
        () => setProblem("Peroun could not save the change; nothing was written."),
      )
      .finally(() => setBusy(false));
  };
  const others = (on: boolean) => {
    setProblem(null);
    notifyOthersSet(on).then(
      () => setState((s) => s && { ...s, others: on }),
      () => setProblem("Peroun could not save this switch."),
    );
  };
  const p = ask?.preview;
  return (
    <>
      <label className="settings-check">
        <input
          type="checkbox"
          checked={state.on}
          disabled={busy || ask !== null}
          aria-describedby={hint}
          onChange={() => review(!state.on)}
        />
        Also notify for agent sessions in terminals
      </label>
      <p id={hint} className="settings-hint">
        Adds two entries to the agent's settings. A notice shows the terminal's title and its state,
        never what was said.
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
            <p key={i} className="cfg-error">
              {visibleText(x.message)}
            </p>
          ))}
          <div className="modal-actions">
            <button type="button" className="dialog-button" onClick={() => setAsk(null)}>
              Cancel
            </button>
            <button
              type="button"
              className="dialog-button"
              data-variant="primary"
              disabled={busy || p.problems.length > 0 || p.previewId === null}
              onClick={() => apply(ask)}
            >
              {ask.on ? "Add" : "Remove"}
            </button>
          </div>
        </section>
      )}
      <label className="settings-check">
        <input type="checkbox" checked={state.others} onChange={() => others(!state.others)} />
        Also from other terminals
      </label>
      {problem && (
        <p className="settings-hint" role="alert">
          {problem}
        </p>
      )}
    </>
  );
}

export default TerminalNotifySettings;
