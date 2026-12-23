import { useId, useState } from "react";
import { defaultMode, MAIN_MODES, setDefaultMode, USE_SETTINGS } from "../chat/modes";
import { ProfilesPanel } from "../profiles/ProfilesPanel";
import { ThemeSelect } from "../ThemeSelect";
import { notificationsEnabled, setNotificationsEnabled } from "./attention";

export function SettingsView({ onProfilesChanged }: { onProfilesChanged?: () => void }) {
  const themeId = useId();
  const notifyHint = useId();
  const [notify, setNotify] = useState(notificationsEnabled);
  const modeId = useId();
  const modeHint = useId();
  const [mode, setMode] = useState(defaultMode);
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
            <option value={USE_SETTINGS}>Use my Claude settings</option>
          </select>
        </div>
        <p id={modeHint} className="settings-hint">
          New and resumed sessions start in this mode. If it is not available, the session starts in
          the mode from your Claude settings and says why.
        </p>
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
          Only while Peroun is in the background. A notification shows the session name and its
          state, never what was said.
        </p>
      </section>
      <section className="settings-section">
        <h3>Connections</h3>
        <ProfilesPanel onChanged={onProfilesChanged} />
      </section>
    </div>
  );
}
