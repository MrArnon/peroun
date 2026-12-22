import { useId } from "react";
import { ProfilesPanel } from "../profiles/ProfilesPanel";
import { ThemeSelect } from "../ThemeSelect";

export function SettingsView({ onProfilesChanged }: { onProfilesChanged?: () => void }) {
  const themeId = useId();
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
        <h3>Connections</h3>
        <ProfilesPanel onChanged={onProfilesChanged} />
      </section>
    </div>
  );
}
