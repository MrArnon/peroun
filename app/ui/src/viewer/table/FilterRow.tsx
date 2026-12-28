import { type KeyboardEvent, useId } from "react";
import type { TableInfo } from "../../api";
import { ConditionMenu } from "./ConditionMenu";
import { type Cond, fits, noValue, TOO_MANY } from "./filters";

type Props = {
  column: TableInfo["columns"][number];
  cond: Cond;
  locked: boolean;
  // now: send at once instead of after the typing pause
  onChange: (cond: Cond, now: boolean) => void;
};

export function FilterField({ column, cond, locked, onChange }: Props) {
  const label = `Filter ${column.name}`;
  const hintId = useId();
  const onKey = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") onChange(cond, true);
    else if (e.key === "Escape" && (cond.value || cond.value2))
      onChange({ ...cond, value: "", value2: "" }, true);
    else return;
    e.preventDefault();
  };
  const field = (which: "value" | "value2", name: string) => (
    <input
      type="text"
      aria-label={name}
      value={cond[which]}
      disabled={locked}
      title={locked ? TOO_MANY : undefined}
      aria-describedby={locked ? hintId : undefined}
      spellCheck={false}
      onChange={(e) => {
        if (fits(e.target.value)) onChange({ ...cond, [which]: e.target.value }, false);
      }}
      onKeyDown={onKey}
    />
  );
  return (
    <div className="tv-filter">
      <ConditionMenu
        column={column.name}
        type={column.type}
        op={cond.op}
        disabled={locked}
        onPick={(op) => onChange({ ...cond, op }, true)}
      />
      {!noValue(cond.op) && field("value", label)}
      {cond.op === "between" && field("value2", `${label}, up to`)}
      {locked && (
        <span id={hintId} className="visually-hidden">
          {TOO_MANY}
        </span>
      )}
    </div>
  );
}
