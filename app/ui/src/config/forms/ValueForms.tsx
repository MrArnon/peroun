import { type ReactNode, useState } from "react";
import { withMarks } from "../../changes/visible";
import { BUILT_IN_STYLES, MAX_PADDING } from "../limits";
import type { Masked, SettingsEdit } from "../types";
import { MaskedValue, Text } from "../view/text";
import { checkCommand, checkModel, isSet, valueAt } from "./checks";
import type { BodyProps } from "./SettingsForm";

const textOf = (v: Masked | undefined) =>
  v?.kind === "plain" && typeof v.value === "string" ? v.value : "";

function FieldError({ text }: { text: string | null }) {
  return text === null ? null : (
    <p className="cfg-error" role="alert">
      <Text text={text} />
    </p>
  );
}

function NotSet({ on, set }: { on: boolean; set(on: boolean): void }) {
  return (
    <label className="cfg-choice">
      <input type="checkbox" checked={on} onChange={(e) => set(e.target.checked)} />
      Not set
    </label>
  );
}

const field = (label: string, input: ReactNode) => (
  <div className="cfg-field">
    <span aria-hidden="true">{label}</span>
    {input}
  </div>
);

export function ModelForm({ view, footer }: BodyProps) {
  const value = valueAt(view, ["model"]);
  const before = textOf(value);
  const masked = value !== undefined && value.kind !== "plain";
  const [text, setText] = useState(before);
  const [unset, setUnset] = useState(value === undefined);
  const changed = !unset && text !== "" && text !== before;
  const error = changed ? checkModel(text) : null;
  const edits: SettingsEdit[] = unset
    ? value === undefined
      ? []
      : [{ op: "remove", path: ["model"] }]
    : changed
      ? [
          masked
            ? { op: "replaceHidden", path: ["model"], value: text }
            : { op: "set", path: ["model"], value: text },
        ]
      : [];
  return (
    <>
      {masked && <MaskedValue value={value} />}
      {field(
        "Model",
        <input
          className="cfg-input"
          aria-label="Model"
          disabled={unset}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />,
      )}
      <NotSet on={unset} set={setUnset} />
      <FieldError text={error} />
      {footer(edits, error !== null)}
    </>
  );
}

const SL = ["statusLine"];
const CMD = ["statusLine", "command"];
const PAD = ["statusLine", "padding"];

export function StatusLineForm({ view, footer }: BodyProps) {
  const command = valueAt(view, CMD);
  const pad = valueAt(view, PAD);
  const set = isSet(view, "statusLine");
  const masked = command !== undefined && command.kind !== "plain";
  const before = textOf(command);
  const padBefore = pad?.kind === "plain" && typeof pad.value === "number" ? String(pad.value) : "";
  const [text, setText] = useState(before);
  const [replacing, setReplacing] = useState(false);
  const [padding, setPadding] = useState(padBefore);
  const [unset, setUnset] = useState(!set);

  const typed = masked ? replacing && text !== "" : text !== before;
  const n = Number(padding);
  const padError =
    padding === "" || (Number.isInteger(n) && n >= 0 && n <= MAX_PADDING)
      ? null
      : `A whole number from 0 to ${MAX_PADDING}`;
  const error = unset
    ? null
    : typed
      ? (checkCommand(text) ?? padError)
      : !masked && text === "" && (set || padding !== "")
        ? "Type a command"
        : padError;
  const padEdits: SettingsEdit[] =
    padding === padBefore
      ? []
      : [padding === "" ? { op: "remove", path: PAD } : { op: "set", path: PAD, value: n }];
  const edits: SettingsEdit[] = unset
    ? set
      ? [{ op: "remove", path: SL }]
      : []
    : !set
      ? text === ""
        ? []
        : [
            {
              op: "set",
              path: SL,
              value: { type: "command", command: text, ...(padding !== "" && { padding: n }) },
            },
          ]
      : [
          ...(!typed
            ? []
            : masked
              ? [{ op: "replaceHidden" as const, path: CMD, value: text }]
              : [{ op: "set" as const, path: CMD, value: text }]),
          ...padEdits,
        ];
  return (
    <>
      {masked && !replacing ? (
        <div className="cfg-actions">
          {command && <MaskedValue value={command} />}
          <button
            type="button"
            className="cfg-button"
            disabled={unset}
            onClick={() => {
              setText("");
              setReplacing(true);
            }}
          >
            Replace command
          </button>
        </div>
      ) : (
        field(
          "Command",
          <textarea
            className="cfg-input cfg-code"
            aria-label="Command"
            rows={3}
            spellCheck={false}
            disabled={unset}
            value={text}
            onChange={(e) => setText(e.target.value)}
          />,
        )
      )}
      {field(
        "Padding",
        <input
          className="cfg-input"
          type="number"
          aria-label="Padding"
          min={0}
          max={MAX_PADDING}
          disabled={unset}
          value={padding}
          onChange={(e) => setPadding(e.target.value)}
        />,
      )}
      <NotSet on={unset} set={setUnset} />
      <FieldError text={error} />
      {footer(edits, error !== null)}
    </>
  );
}

// A style name never holds a line break, so this option value cannot clash with one.
const KEEP = "\n";

export function OutputStyleForm({ view, overview, footer }: BodyProps) {
  const value = valueAt(view, ["outputStyle"]);
  const before = textOf(value);
  const found = overview.levels
    .flatMap((l) => l.items)
    .filter((i) => i.kind === "outputStyle")
    .map((i) => i.name.replace(/\.md$/i, ""));
  const names = [...new Set([...BUILT_IN_STYLES, ...found, ...(before ? [before] : [])])];
  const masked = value !== undefined && value.kind !== "plain";
  const start = masked ? KEEP : before;
  const [chosen, setChosen] = useState(start);
  const edits: SettingsEdit[] =
    chosen === start
      ? []
      : [
          chosen === ""
            ? { op: "remove", path: ["outputStyle"] }
            : masked
              ? { op: "replaceHidden", path: ["outputStyle"], value: chosen }
              : { op: "set", path: ["outputStyle"], value: chosen },
        ];
  return (
    <>
      {value && value.kind !== "plain" && <MaskedValue value={value} />}
      {field(
        "Output style",
        <select
          aria-label="Output style"
          value={chosen}
          onChange={(e) => setChosen(e.target.value)}
        >
          {masked && <option value={KEEP}>Keep the current value</option>}
          <option value="">Not set</option>
          {names.map((name) => (
            <option key={name} value={name}>
              {withMarks(name)}
            </option>
          ))}
        </select>,
      )}
      {footer(edits, false)}
    </>
  );
}
