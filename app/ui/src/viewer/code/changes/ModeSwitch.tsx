import { useId } from "react";
import type { ViewerMode } from "../../types";

export type DiffLayout = "inline" | "side";

function Radios<T extends string>(props: {
  label: string;
  value: T;
  options: [T, string][];
  onChange: (value: T) => void;
}) {
  const name = useId();
  return (
    <div role="radiogroup" aria-label={props.label} className="code-radios">
      {props.options.map(([value, text]) => (
        <label key={value}>
          <input
            type="radio"
            name={name}
            checked={props.value === value}
            onChange={() => props.onChange(value)}
          />
          {text}
        </label>
      ))}
    </div>
  );
}

type Props = {
  mode: ViewerMode;
  onMode: (mode: ViewerMode) => void;
  layout: DiffLayout;
  onLayout: (layout: DiffLayout) => void;
  whole: boolean;
  onWhole: (whole: boolean) => void;
};

export function ModeSwitch({ mode, onMode, layout, onLayout, whole, onWhole }: Props) {
  return (
    <>
      <Radios
        label="View"
        value={mode}
        options={[
          ["file", "File"],
          ["diff", "Diff"],
        ]}
        onChange={onMode}
      />
      {mode === "diff" ? (
        <>
          <Radios
            label="Diff layout"
            value={layout}
            options={[
              ["inline", "Inline"],
              ["side", "Side by side"],
            ]}
            onChange={onLayout}
          />
          <button type="button" aria-pressed={whole} onClick={() => onWhole(!whole)}>
            Whole file
          </button>
        </>
      ) : null}
    </>
  );
}
