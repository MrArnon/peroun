import type { RefObject } from "react";
import type { FieldFn, Kind } from "./McpAddForm";
import { type Pair, Pairs } from "./Pairs";

const KINDS: { id: Kind; label: string }[] = [
  { id: "stdio", label: "Local program" },
  { id: "http", label: "Web address (HTTP)" },
  { id: "sse", label: "Web address (SSE)" },
];

type Props = {
  ids: string;
  kind: Kind;
  setKind: (k: Kind) => void;
  field: FieldFn;
  command: string;
  setCommand: (v: string) => void;
  args: string;
  setArgs: (v: string) => void;
  url: string;
  setUrl: (v: string) => void;
  pairs: Pair[];
  setPairs: (p: Pair[]) => void;
  values: RefObject<Map<number, HTMLInputElement>>;
};

export function KindFields(p: Props) {
  return (
    <>
      <fieldset className="mcp-fieldset">
        <legend>Kind</legend>
        {KINDS.map((k) => (
          <label key={k.id} className="mcp-choice">
            <input
              type="radio"
              name={`${p.ids}-kind`}
              checked={p.kind === k.id}
              onChange={() => p.setKind(k.id)}
            />
            {k.label}
          </label>
        ))}
      </fieldset>
      {p.kind === "stdio" ? (
        <>
          {p.field(
            "command",
            "Program",
            <input
              id={`${p.ids}-command`}
              type="text"
              spellCheck={false}
              value={p.command}
              onChange={(e) => p.setCommand(e.target.value)}
            />,
          )}
          {p.field(
            "args",
            "Arguments",
            <textarea
              id={`${p.ids}-args`}
              rows={3}
              spellCheck={false}
              aria-describedby={`${p.ids}-args-hint`}
              value={p.args}
              onChange={(e) => p.setArgs(e.target.value)}
            />,
          )}
          <span id={`${p.ids}-args-hint`} className="mcp-hint">
            One per line; no quoting needed.
          </span>
          <Pairs noun="variable" pairs={p.pairs} values={p.values} onChange={p.setPairs} />
        </>
      ) : (
        <>
          {p.field(
            "url",
            "URL",
            <input
              id={`${p.ids}-url`}
              type="text"
              inputMode="url"
              spellCheck={false}
              value={p.url}
              onChange={(e) => p.setUrl(e.target.value)}
            />,
          )}
          <Pairs noun="header" pairs={p.pairs} values={p.values} onChange={p.setPairs} />
        </>
      )}
    </>
  );
}
