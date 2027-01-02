import { useId, useState } from "react";
import { type Sounds, setSounds, sounds } from "../../notify";

const TICKS: [keyof Sounds, string][] = [
  ["needsYou", "Needs you"],
  ["finished", "Finished"],
  ["failed", "Failed"],
];

const PLAIN = { border: 0, margin: 0, padding: 0 };

/** `disabled`: notifications are off. */
export function SoundRows({ disabled = false }: { disabled?: boolean }) {
  const [ticks, setTicks] = useState(sounds);
  const note = useId();
  return (
    <fieldset style={PLAIN} disabled={disabled} aria-describedby={note}>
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
