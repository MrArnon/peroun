import { useId, useState } from "react";
import { ProfilesPanel } from "../profiles/ProfilesPanel";
import { ThemeSelect } from "../ThemeSelect";
import { notificationsEnabled, setNotificationsEnabled } from "./attention";

export function SettingsView({ onProfilesChanged }: { onProfilesChanged?: () => void }) {
  const themeId = useId();
  const notifyHint = useId();
  const [notify, setNotify] = useState(notificationsEnabled);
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
