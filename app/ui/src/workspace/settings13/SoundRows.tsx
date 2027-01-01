import { useEffect, useId, useState } from "react";
import { type Sounds, setSounds, sounds } from "../../notify";
import { notificationsEnabled } from "../attention";

const TICKS: [keyof Sounds, string][] = [
  ["needsYou", "Needs you"],
  ["finished", "Finished"],
  ["failed", "Failed"],
];

const PLAIN = { border: 0, margin: 0, padding: 0 };

export function SoundRows() {
  const [ticks, setTicks] = useState(sounds);
  const [on, setOn] = useState(notificationsEnabled);
  const note = useId();
  // The notifications switch beside this group tells no one; its change event bubbles here.
  useEffect(() => {
    const follow = () => setOn(notificationsEnabled());
    document.addEventListener("change", follow);
    return () => document.removeEventListener("change", follow);
  }, []);
  return (
    <fieldset style={PLAIN} disabled={!on} aria-describedby={note}>
      <legend>Play a sound</legend>
      {TICKS.map(([kind, label]) => (
        <label key={kind} className="settings-check">
          <input
            type="checkbox"
            checked={ticks[kind]}
            onChange={(e) => {
              const next = { ...ticks, [kind]: e.target.checked };
              setTicks(next);
              setSounds(next);
            }}
          />
          {label}
        </label>
      ))}
      <p id={note} className="settings-hint">
        Where the system supports it
      </p>
    </fieldset>
  );
}

export default SoundRows;
