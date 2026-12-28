import { fits } from "./filters";
import { ROWS_CONTAINING } from "./limits";

type Props = { value: string; onChange: (value: string, now: boolean) => void };

export function AnyCell({ value, onChange }: Props) {
  return (
    <div className="tv-any">
      <input
        type="text"
        aria-label={ROWS_CONTAINING}
        placeholder={ROWS_CONTAINING}
        value={value}
        spellCheck={false}
        onChange={(e) => {
          if (fits(e.target.value)) onChange(e.target.value, false);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") onChange(value, true);
          else if (e.key === "Escape" && value) onChange("", true);
          else return;
          e.preventDefault();
        }}
      />
    </div>
  );
}
