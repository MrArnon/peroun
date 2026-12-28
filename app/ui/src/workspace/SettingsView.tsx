import { useEffect, useId, useRef, useState } from "react";
import { AgentSettingsSlot } from "../agents/AgentSettingsSlot";
import { setShiftTabCycles, shiftTabCycles } from "../chat/modeCycle";
import { defaultMode, MAIN_MODES, setDefaultMode, USE_SETTINGS } from "../chat/modes";
import { LanguageSettingsSlot } from "../editor/lsp/LanguageSettingsSlot";
import { groupLabel, NO_FOLDER } from "../grouping";
import {
  HIDDEN_KEY,
  setCollapseByDefault,
  useCollapseByDefault,
  useGroupList,
} from "../groupPrefs";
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
import { notificationsEnabled, setNotificationsEnabled } from "./attention";
import { initGit, LIVE_REMOVAL_CHOICES, liveRemoval, setInitGit, setLiveRemoval } from "./store";

function testText(result: TestResult): string {
  switch (result.outcome) {
    case "sent":
      return "Sent. If nothing appeared, allow notifications for Peroun in your system's notification settings and check that do-not-disturb is off.";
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
  const [result, setResult] = useState("");
  const button = useRef<HTMLButtonElement>(null);
  const refocus = useRef(false);
  useEffect(() => {
    if (busy || !refocus.current) return;
    refocus.current = false;
    // Disabling the focused button drops focus to the body; give it back unless the user moved on.
    if (document.activeElement === document.body) button.current?.focus();
  }, [busy]);
  const send = async () => {
    refocus.current = document.activeElement === button.current;
    setBusy(true);
    setResult("");
    const answer = await sendTestNotification();
    setResult(testText(answer));
    setBusy(false);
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
        Send a test notification
      </button>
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
  const cyclesHint = useId();
  const hidden = useGroupList(HIDDEN_KEY);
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
  }, [hidden.list]);

  const show = (key: string) => {
    focusAfterShow.current = hidden.list.indexOf(key);
    // An unchanged list never runs the effect, which would leave the target armed.
    if (!hidden.remove(key)) focusAfterShow.current = null;
  };
  return (
    <div className="settings">
      <section className="settings-section">
        <h3>Appearance</h3>
        <div className="settings-row">
          <label htmlFor={themeId}>Theme</label>
          <ThemeSelect id={themeId} />
        </div>
      </section>
      <section className="settings-section">
        <h3>Sessions</h3>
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
        {hidden.list.length === 0 ? (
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
                    aria-describedby={key === NO_FOLDER ? noFolderNote : undefined}
                    onClick={() => show(key)}
                  >
                    Show<span className="visually-hidden"> {groupLabel(key)}</span>
                  </button>
                </li>
              ))}
            </ul>
          </div>
        )}
      </section>
      <section className="settings-section">
        <h3>Notifications</h3>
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
          When a session is out of view: Peroun is in the background, or the session's tab is not
          showing. A notification shows the session name and its state, never what was said.
        </p>
        {problem && <ProblemLine problem={problem} />}
        <TestNotification />
      </section>
      <section className="settings-section">
        <h3>Connections</h3>
        <ProfilesPanel onChanged={onProfilesChanged} />
      </section>
      <section className="settings-section">
        <h3>Viewers</h3>
        <QueryToolSetting />
      </section>
      <LanguageSettingsSlot />
      <AgentSettingsSlot />
    </div>
  );
}
