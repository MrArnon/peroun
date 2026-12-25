import type { RefObject } from "react";

let nextId = 0;

export type Pair = { id: number; name: string };

type Props = {
  /** "variable" or "header". */
  noun: string;
  pairs: Pair[];
  values: RefObject<Map<number, HTMLInputElement>>;
  onChange: (pairs: Pair[]) => void;
};

// Values stay in their uncontrolled inputs, so they are never copied into React state.
export function Pairs({ noun, pairs, values, onChange }: Props) {
  const title = noun === "header" ? "Headers" : "Environment";
  return (
    <fieldset className="mcp-fieldset">
      <legend>{title}</legend>
      {pairs.map((p, i) => (
        <div key={p.id} className="mcp-pair">
          <input
            type="text"
            aria-label={`${noun === "header" ? "Header" : "Variable"} name ${i + 1}`}
            placeholder="NAME"
            spellCheck={false}
            autoComplete="off"
            value={p.name}
            onChange={(e) =>
              onChange(pairs.map((q) => (q.id === p.id ? { ...q, name: e.target.value } : q)))
            }
          />
          <input
            type="password"
            aria-label={`Value ${i + 1}`}
            autoComplete="off"
            ref={(el) => {
              if (el) values.current.set(p.id, el);
              else values.current.delete(p.id);
            }}
          />
          <button
            type="button"
            className="dialog-button"
            aria-label={`Remove ${noun} ${i + 1}`}
            onClick={() => onChange(pairs.filter((q) => q.id !== p.id))}
          >
            Remove
          </button>
        </div>
      ))}
      <button
        type="button"
        className="dialog-button mcp-add-pair"
        onClick={() => onChange([...pairs, { id: nextId++, name: "" }])}
      >
        Add {noun}
      </button>
      <span className="mcp-hint">Values are kept in the system keychain.</span>
    </fieldset>
  );
}

export const readPairs = (pairs: Pair[], values: Map<number, HTMLInputElement>) =>
  pairs
    .map((p) => ({ name: p.name.trim(), value: values.get(p.id)?.value ?? "" }))
    .filter((p) => p.name !== "" || p.value !== "");

export const clearValues = (values: Map<number, HTMLInputElement>) => {
  for (const el of values.values()) el.value = "";
};
