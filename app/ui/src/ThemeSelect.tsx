import { useState } from "react";
import { getThemeChoice, setThemeChoice, type ThemeChoice } from "./theme";

export function ThemeSelect({ id }: { id?: string }) {
  const [choice, setChoice] = useState<ThemeChoice>(getThemeChoice);
  return (
    <select
      id={id}
      aria-label="Theme"
      value={choice}
      onChange={(e) => {
        const c = e.target.value as ThemeChoice;
        setThemeChoice(c);
        setChoice(c);
      }}
    >
      <option value="system">System</option>
      <option value="light">Light</option>
      <option value="dark">Dark</option>
    </select>
  );
}
