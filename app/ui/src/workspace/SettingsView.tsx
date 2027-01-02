import { lazy, Suspense, useEffect, useId, useRef, useState } from "react";
import type { NodeStatus } from "../agent-types";
import { AgentSettingsSlot } from "../agents/AgentSettingsSlot";
import { nodeStatus } from "../api";
import { setShiftTabCycles, shiftTabCycles } from "../chat/modeCycle";
import { defaultMode, MAIN_MODES, setDefaultMode, USE_SETTINGS } from "../chat/modes";
import { setUnfoldedByDefault, unfoldedByDefault } from "../chat/toolFold";
import { LanguageSettingsSlot } from "../editor/lsp/LanguageSettingsSlot";
import { groupLabel, NO_FOLDER, OTHER_FOLDERS } from "../grouping";
import {
  HIDDEN_KEY,
  HIDDEN_SESSIONS_KEY,
  setCollapseByDefault,
  useCollapseByDefault,
  useGroupList,
} from "../groupPrefs";
import { currentPlatform } from "../keyboard";
import {
  lastNotifyProblem,
  type NotifyProblem,
  onNotifyProblem,
  REASON_TEXT,
  sendTestNotification,
  type TestResult,
} from "../notify";
import { ProfilesPanel } from "../profiles/ProfilesPanel";
import { ThemeSelect } from "../ThemeSelect";
import { linksOpenInViewer, setLinksOpenInViewer } from "../viewer/openFile";
import { QueryToolSetting } from "../viewer/table/QueryToolSetting";
import {
  notificationsEnabled,
  notifyInFront,
  setNotificationsEnabled,
  setNotifyInFront,
} from "./attention";
import { DraftsRow } from "./settings13/DraftsRow";
import { KeepAwakeRows } from "./settings13/KeepAwakeRows";
import { QuitGuardRow } from "./settings13/QuitGuardRow";
import { SoundRows } from "./settings13/SoundRows";
import { type FoldId, SettingsFold, useSettingsFolds } from "./settingsFolds";
import { initGit, LIVE_REMOVAL_CHOICES, liveRemoval, setInitGit, setLiveRemoval } from "./store";

// In the attention listener's chunk, which loads after the first paint anyway.
const TerminalNotifySettings = lazy(() =>
  import("./terminalNotify").then((m) => ({ default: m.TerminalNotifySettings })),
);

const NodePanel = lazy(() => import("./NodePanel").then((m) => ({ default: m.NodePanel })));

function NodeSlot() {
  const [status, setStatus] = useState<NodeStatus | null>(null);
  useEffect(() => {
    let alive = true;
    Promise.resolve()
      .then(() => nodeStatus(false))
      .then(
        (s) => alive && s && setStatus(s),
        () => {},
      );
    return () => {
      alive = false;
    };
  }, []);
  if (!status || status.state === "ok") return null;
  return (
    <Suspense>
      <NodePanel where="settings" status={status} />
    </Suspense>
  );
}

// Re-exported so opening a category from outside loads it with the view, not as a chunk of its own.
export { unfoldSetting } from "./settingsFolds";

// otherFolders' key, spelled here so the first chunk keeps no preload entry for it.
const HIDDEN_OTHER_FOLDERS_KEY = "peroun.hiddenOtherFolders";

const ALLOW = "allow notifications for Peroun in your system's notification settings";

function testText(result: TestResult & { inFront: boolean }): string {
  switch (result.outcome) {
    case "sent": {
      if (currentPlatform() !== "mac")
        return `Sent. If nothing appeared, ${ALLOW} and check that do-not-disturb is off.`;
      const held = result.inFront
        ? " Peroun was in front, so macOS may have put it in the notification list without a banner."
        : "";
      return `Handed to the system.${held} If nothing appeared, ${ALLOW} and check that do-not-disturb is off.`;
    }
    case "blocked":
      return "Blocked by the system. Allow notifications for Peroun in your system's notification settings, then try again.";
    case "failed":
      return `Not sent: ${REASON_TEXT[result.reason]}.`;
  }
}

function ProblemLine({ problem }: { problem: NotifyProblem }) {
  const when = new Date(problem.at);
  return (
    <p className="settings-hint">
      The last notification, at{" "}
      <time dateTime={when.toISOString()}>{when.toLocaleTimeString()}</time>,{" "}
      {problem.outcome === "blocked"
        ? "was blocked by the system. Allow notifications for Peroun in your system's notification settings."
        : `was not shown: ${REASON_TEXT[problem.reason]}.`}
    </p>
  );
}

function TestNotification() {
  const [busy, setBusy] = useState(false);
  const [left, setLeft] = useState(0);
  const [result, setResult] = useState("");
  const button = useRef<HTMLButtonElement>(null);
  const cancelButton = useRef<HTMLButtonElement>(null);
  const refocus = useRef(false);
  const countdown = useRef<AbortController | null>(null);
  useEffect(() => () => countdown.current?.abort(), []);
  useEffect(() => {
    if (left > 0 && refocus.current) cancelButton.current?.focus();
  }, [left]);
  useEffect(() => {
    if (busy || !refocus.current) return;
    refocus.current = false;
    // Disabling the focused button drops focus to the body; give it back unless the user moved on.
    if (document.activeElement === document.body) button.current?.focus();
  }, [busy]);
  const send = async () => {
    refocus.current = document.activeElement === button.current;
    const abort = new AbortController();
    countdown.current = abort;
    setBusy(true);
    setResult("");
    try {
      const answer = await sendTestNotification({ signal: abort.signal, onTick: setLeft });
      setResult(testText(answer));
    } catch (e) {
      if (!abort.signal.aborted) throw e;
    } finally {
      if (countdown.current === abort) countdown.current = null;
      setLeft(0);
      setBusy(false);
    }
  };
  return (
    <>
      <button
        ref={button}
        type="button"
        className="dialog-button"
        disabled={busy}
        aria-busy={busy || undefined}
        onClick={() => void send()}
      >
        {left > 0 ? `Sending in ${left}…` : "Send a test notification"}
      </button>
      {left > 0 && (
        <button
          ref={cancelButton}
          type="button"
          className="dialog-button"
          onClick={() => countdown.current?.abort()}
        >
          Cancel
        </button>
      )}
      <p role="status" className="settings-hint">
        {result}
      </p>
    </>
  );
}

export function SettingsView({ onProfilesChanged }: { onProfilesChanged?: () => void }) {
  const themeId = useId();
  const notifyHint = useId();
  const [notify, setNotify] = useState(notificationsEnabled);
  const inFrontHint = useId();
  const [inFront, setInFront] = useState(notifyInFront);
  const [problem, setProblem] = useState(lastNotifyProblem);
  useEffect(() => onNotifyProblem(setProblem), []);
  const modeId = useId();
  const modeHint = useId();
  const [mode, setMode] = useState(defaultMode);
  const removalId = useId();
  const [removal, setRemoval] = useState(liveRemoval);
  const [git, setGit] = useState(initGit);
  const [links, setLinks] = useState(linksOpenInViewer);
  const [cycles, setCycles] = useState(shiftTabCycles);
  const [unfolded, setUnfolded] = useState(unfoldedByDefault);
  const cyclesHint = useId();
  const hidden = useGroupList(HIDDEN_KEY);
  const kept = useGroupList(HIDDEN_OTHER_FOLDERS_KEY).list;
  const hiddenIds = new Set(useGroupList(HIDDEN_SESSIONS_KEY).list);
  // Only the kept ids still hidden count; Settings has no session rows to group.
  const others = kept.filter((id) => hiddenIds.has(id)).length;
  const [refused, setRefused] = useState(false);
  const collapseGroups = useCollapseByDefault();
  const collapseBox = useRef<HTMLInputElement>(null);
  const hiddenList = useRef<HTMLUListElement>(null);
  const focusAfterShow = useRef<number | null>(null);
  const noFolderNote = useId();

  // biome-ignore lint/correctness/useExhaustiveDependencies: runs after the hidden list changes
  useEffect(() => {
    const at = focusAfterShow.current;
    if (at === null) return;
    focusAfterShow.current = null;
    const buttons = hiddenList.current?.querySelectorAll<HTMLButtonElement>("button") ?? [];
    (buttons[Math.min(at, buttons.length - 1)] ?? collapseBox.current)?.focus();
  }, [hidden.list, others]);

  const show = (key: string) => {
    focusAfterShow.current = hidden.list.indexOf(key);
    // An unchanged list never runs the effect, which would leave the target armed.
    if (!hidden.remove(key)) focusAfterShow.current = null;
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: a changed row ends the refusal
  useEffect(() => setRefused(false), [hidden.list, others]);
  const showOthers = () => {
    const at = hidden.list.length;
    import("./otherFolders").then(
      ({ showOtherFolders }) => {
        const ok = showOtherFolders();
        setRefused(!ok);
        if (ok) focusAfterShow.current = at;
      },
      () => setRefused(true),
    );
  };
  const folds = useSettingsFolds();
  const fold = (id: FoldId) => ({ folded: folds.isFolded(id), onToggle: () => folds.toggle(id) });
  return (
    <div className="settings">
      <button type="button" className="settings-fold-all" onClick={folds.foldAll}>
        {folds.all ? "Unfold all" : "Fold all"}
      </button>
      <SettingsFold title="Appearance" {...fold("appearance")}>
        <div className="settings-row">
          <label htmlFor={themeId}>Theme</label>
          <ThemeSelect id={themeId} />
        </div>
      </SettingsFold>
      <SettingsFold title="Sessions" {...fold("sessions")}>
        <div className="settings-row">
          <label htmlFor={modeId}>Default mode for new sessions</label>
          <select
            id={modeId}
            value={mode}
            aria-describedby={modeHint}
            onChange={(e) => {
              setMode(e.target.value);
              setDefaultMode(e.target.value);
            }}
          >
            {MAIN_MODES.map((m) => (
              <option key={m.value} value={m.value}>
                {m.label}
              </option>
            ))}
            <option value={USE_SETTINGS}>Use my agent settings</option>
          </select>
        </div>
        <p id={modeHint} className="settings-hint">
          New and resumed sessions start in this mode. If it is not available, the session starts in
          the mode from your agent settings and says why.
        </p>
        <div className="settings-row">
          <label htmlFor={removalId}>Remove closed sessions from Live after</label>
          <select
            id={removalId}
            value={removal}
            onChange={(e) => {
              setRemoval(e.target.value);
              setLiveRemoval(e.target.value);
            }}
          >
            {LIVE_REMOVAL_CHOICES.map((c) => (
              <option key={c.value} value={c.value}>
                {c.label}
              </option>
            ))}
          </select>
        </div>
        <label className="settings-check">
          <input
            type="checkbox"
            checked={git}
            onChange={(e) => {
              setGit(e.target.checked);
              setInitGit(e.target.checked);
            }}
          />
          Create a git repository when a folder has none
        </label>
        <label className="settings-check">
          <input
            type="checkbox"
            checked={links}
            onChange={(e) => {
              setLinks(e.target.checked);
              setLinksOpenInViewer(e.target.checked);
            }}
          />
          Open file links in Peroun
        </label>
        <label className="settings-check">
          <input
            type="checkbox"
            checked={cycles}
            aria-describedby={cyclesHint}
            onChange={(e) => {
              setCycles(e.target.checked);
              setShiftTabCycles(e.target.checked);
            }}
          />
          Shift+Tab in the message box changes the mode
        </label>
        <p id={cyclesHint} className="settings-hint">
          Turn off to move focus back with Shift+Tab, as elsewhere.
        </p>
        <label className="settings-check">
          <input
            ref={collapseBox}
            type="checkbox"
            checked={collapseGroups}
            onChange={(e) => setCollapseByDefault(e.target.checked)}
          />
          Collapse repository groups by default
        </label>
        {hidden.list.length === 0 && others === 0 ? (
          <p className="settings-hint">
            To hide a repository, open the options menu on its group in the sidebar.
          </p>
        ) : (
          <div className="settings-hidden">
            <h4>Hidden repositories</h4>
            <ul ref={hiddenList}>
              {hidden.list.map((key) => (
                <li key={key} className="settings-row">
                  <span>{groupLabel(key)}</span>
                  {key === NO_FOLDER ? (
                    <span id={noFolderNote} className="visually-hidden">
                      Sessions without a folder
                    </span>
                  ) : null}
                  <button
                    type="button"
                    aria-label={`Show ${groupLabel(key)}`}
                    aria-describedby={key === NO_FOLDER ? noFolderNote : undefined}
                    onClick={() => show(key)}
                  >
                    Show<span className="visually-hidden"> {groupLabel(key)}</span>
                  </button>
                </li>
              ))}
              {others ? (
                <li className="settings-row">
                  <span>{OTHER_FOLDERS}</span>
                  <span>
                    {others} hidden {others === 1 ? "session" : "sessions"}
                  </span>
                  <button type="button" aria-label={`Show ${OTHER_FOLDERS}`} onClick={showOthers}>
                    Show
                  </button>
                </li>
              ) : null}
            </ul>
            {refused ? <p role="alert">Peroun could not save this change.</p> : null}
          </div>
        )}
        <KeepAwakeRows />
        <QuitGuardRow />
        <DraftsRow />
      </SettingsFold>
      <SettingsFold title="Chat" {...fold("chat")}>
        <label className="settings-check">
          <input
            type="checkbox"
            checked={unfolded}
            onChange={(e) => {
              setUnfolded(e.target.checked);
              setUnfoldedByDefault(e.target.checked);
            }}
          />
          Show tool details unfolded
        </label>
      </SettingsFold>
      <SettingsFold title="Notifications" {...fold("notifications")}>
        <label className="settings-check">
          <input
            type="checkbox"
            checked={notify}
            aria-describedby={notifyHint}
            onChange={(e) => {
              setNotify(e.target.checked);
              setNotificationsEnabled(e.target.checked);
            }}
          />
          Notify me when a session needs me or finishes
        </label>
        <p id={notifyHint} className="settings-hint">
          A notification shows the session name and its state, never what was said.
        </p>
        <label className="settings-check">
          <input
            type="checkbox"
            checked={inFront}
            disabled={!notify}
            aria-describedby={inFrontHint}
            onChange={(e) => {
              setInFront(e.target.checked);
              setNotifyInFront(e.target.checked);
            }}
          />
          Also notify while Peroun is in front
        </label>
        <p id={inFrontHint} className="settings-hint">
          By default you are notified only while Peroun is in the background. On macOS, banners show
          only then; while Peroun is in front, notices show inside its window.
        </p>
        {problem && <ProblemLine problem={problem} />}
        <TestNotification />
        <Suspense>
          <TerminalNotifySettings />
        </Suspense>
        <SoundRows disabled={!notify} />
      </SettingsFold>
      <SettingsFold title="Connections" {...fold("connections")}>
        <ProfilesPanel onChanged={onProfilesChanged} />
      </SettingsFold>
      <SettingsFold title="Viewers" {...fold("viewers")}>
        <QueryToolSetting />
      </SettingsFold>
      <SettingsFold title="Language servers" {...fold("languages")}>
        <LanguageSettingsSlot />
      </SettingsFold>
      <SettingsFold title="Agents" {...fold("agents")}>
        <NodeSlot />
        <AgentSettingsSlot />
      </SettingsFold>
    </div>
  );
}
