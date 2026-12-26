import { useId } from "react";
import type { Side } from "./sides";

export function SideSwitch({
  side,
  counts,
  onChange,
}: {
  side: Side;
  counts: { staged: number; unstaged: number } | null;
  onChange: (side: Side) => void;
}) {
  const name = useId();
  const choices: [Side, string, number | undefined][] = [
    ["all", "All", undefined],
    ["staged", "Staged", counts?.staged],
    ["unstaged", "Not staged", counts?.unstaged],
  ];
  return (
    <div className="changes-sides" role="radiogroup" aria-label="Show">
      {choices.map(([value, label, count]) => (
        <label key={value}>
          <input
            type="radio"
            name={name}
            checked={side === value}
            onChange={() => onChange(value)}
          />
          {label}
          {count !== undefined && (
            <>
              {" "}
              <span className="changes-side-count">{count}</span>
            </>
          )}
        </label>
      ))}
    </div>
  );
}
