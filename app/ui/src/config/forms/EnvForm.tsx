import { useState } from "react";
import { withMarks } from "../../changes/visible";
import { MAX_ENV_VARS } from "../limits";
import type { Masked, SettingsEdit } from "../types";
import { Code, MaskedValue, Text } from "../view/text";
import { checkEnvName, checkValue, membersOf, valueAt } from "./checks";
import type { BodyProps } from "./SettingsForm";

// value: the row as read (null for a new row); replace: write-only text for a masked value
type Row = {
  k: number;
  name: string;
  value: Masked | null;
  text: string;
  replace: string | null;
  removed: boolean;
};

const shown = (v: Masked) =>
  v.kind === "plain" ? (typeof v.value === "string" ? v.value : JSON.stringify(v.value)) : "";

export function EnvForm({ view, footer }: BodyProps) {
  const [rows, setRows] = useState<Row[]>(() =>
    membersOf(view, "env").map(([name, value], k) => ({
      k,
      name,
      value,
      text: shown(value),
      replace: null,
      removed: false,
    })),
  );
  const whole = valueAt(view, ["env"]);
  if (whole !== undefined && whole.kind !== "plain") {
    return (
      <>
        <p className="cfg-line">Hidden; replace it outside the forms</p>
        {footer([], true)}
      </>
    );
  }
  const change = (k: number, next: Partial<Row>) =>
    setRows((all) => all.map((r) => (r.k === k ? { ...r, ...next } : r)));
  const live = rows.filter((r) => !r.removed);

  const edits: SettingsEdit[] = [];
  const errors = new Map<number, string>();
  for (const r of rows) {
    const path = ["env", r.name];
    if (r.removed) {
      if (r.value) edits.push({ op: "remove", path });
      continue;
    }
    const masked = r.value !== null && r.value.kind !== "plain";
    const text = masked ? (r.replace ?? "") : r.text;
    let error = text === "" ? null : checkValue(text);
    if (r.value === null && (r.name !== "" || text !== "")) {
      error =
        (r.name === "" ? "Type a name" : checkEnvName(r.name)) ??
        (live.some((o) => o !== r && o.name === r.name) ? "This name is already set" : error);
    }
    if (error) errors.set(r.k, error);
    else if (masked && text !== "") edits.push({ op: "replaceHidden", path, value: text });
    else if (!masked && r.name !== "" && (r.value === null || text !== shown(r.value))) {
      edits.push({ op: "set", path, value: text });
    }
  }
  const clear = () => setRows((all) => all.map((r) => ({ ...r, replace: null })));

  return (
    <>
      <ul className="cfg-list" aria-label="Variables">
        {live.map((r) => {
          const masked = r.value !== null && r.value.kind !== "plain";
          const error = errors.get(r.k);
          return (
            <li key={r.k} className="cfg-list-row">
              {r.value === null ? (
                <input
                  className="cfg-input"
                  aria-label="Name"
                  value={r.name}
                  onChange={(e) => change(r.k, { name: e.target.value })}
                />
              ) : (
                <Code text={r.name} />
              )}
              {!masked ? (
                <input
                  className="cfg-input"
                  aria-label={`Value of ${r.name || "the new variable"}`}
                  value={r.text}
                  onChange={(e) => change(r.k, { text: e.target.value })}
                />
              ) : r.replace === null ? (
                <>
                  {r.value && <MaskedValue value={r.value} />}
                  <button
                    type="button"
                    className="cfg-button"
                    aria-label={`Replace value: ${withMarks(r.name)}`}
                    onClick={() => change(r.k, { replace: "" })}
                  >
                    Replace value
                  </button>
                </>
              ) : (
                <input
                  type="password"
                  className="cfg-input"
                  aria-label={`New value of ${r.name}`}
                  autoComplete="off"
                  value={r.replace}
                  onChange={(e) => change(r.k, { replace: e.target.value })}
                />
              )}
              <button
                type="button"
                className="cfg-button"
                aria-label={`Remove: ${withMarks(r.name) || "the new variable"}`}
                onClick={() => change(r.k, { removed: true })}
              >
                Remove
              </button>
              {error && (
                <p className="cfg-error" role="alert">
                  <Text text={error} />
                </p>
              )}
            </li>
          );
        })}
      </ul>
      <div className="cfg-actions">
        <button
          type="button"
          className="cfg-button"
          disabled={live.length >= MAX_ENV_VARS}
          onClick={() =>
            setRows((all) => [
              ...all,
              { k: all.length, name: "", value: null, text: "", replace: null, removed: false },
            ])
          }
        >
          Add variable
        </button>
      </div>
      {footer(edits, errors.size > 0, clear)}
    </>
  );
}
