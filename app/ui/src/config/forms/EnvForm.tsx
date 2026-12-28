import { useState } from "react";
import { withMarks } from "../../changes/visible";
import { configMoveKey } from "../configApi";
import { MAX_ENV_VARS, MAX_PROFILE_NAME_CHARS } from "../limits";
import type { Masked, SettingsEdit } from "../types";
import { Code, MaskedValue, Text } from "../view/text";
import { checkEnvName, checkValue, membersOf, valueAt } from "./checks";
import { useReview } from "./review";
import type { BodyProps } from "./SettingsForm";

// Exact names only: the action is not offered for another spelling.
const KEY_NAMES = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];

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

const nameError = (name: string, count: number) =>
  count === 0 || count > MAX_PROFILE_NAME_CHARS
    ? `1 to ${MAX_PROFILE_NAME_CHARS} characters`
    : /\p{Cc}/u.test(name)
      ? "No control characters"
      : null;

type Move = ReturnType<typeof useReview>;

function MoveField({
  name,
  move,
  onAsk,
  onCancel,
}: {
  name: string;
  move: Move;
  onAsk(profile: string): void;
  onCancel(): void;
}) {
  const [profile, setProfile] = useState("");
  const count = Array.from(profile).length;
  const error = nameError(profile, count);
  return (
    <div className="cfg-move">
      <label className="cfg-field">
        <span>Profile name</span>
        <input
          className="cfg-input"
          value={profile}
          autoComplete="off"
          aria-invalid={profile !== "" && error !== null}
          onChange={(e) => setProfile(e.target.value)}
        />
      </label>
      <span className={error !== null && count > 0 ? "cfg-error" : "cfg-count"}>
        {count}/{MAX_PROFILE_NAME_CHARS}
        {count > 0 && error !== null && ` (${error})`}
      </span>
      <button
        type="button"
        className="cfg-button"
        aria-label={`Review the move of ${withMarks(name)}`}
        disabled={error !== null}
        onClick={() => error === null && onAsk(profile)}
      >
        Review
      </button>
      <button type="button" className="cfg-button" onClick={onCancel}>
        Cancel
      </button>
      {move.error !== null && (
        <p className="cfg-error" role="alert">
          <Text text={move.error} />
        </p>
      )}
    </div>
  );
}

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
  const [moving, setMoving] = useState<number | null>(null);
  const [warning, setWarning] = useState<string | null>(null);
  const move = useReview((saved, _itemId, line) => {
    if (!saved) return;
    setMoving(null);
    setWarning(line ?? null);
  });
  const whole = valueAt(view, ["env"]);
  if (whole !== undefined && whole.kind !== "plain") {
    return (
      <>
        <p className="cfg-line">Hidden; replace it outside the forms</p>
        {footer([], true)}
      </>
    );
  }
  const itemId = view.itemId;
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
              {r.value !== null && itemId !== null && KEY_NAMES.includes(r.name) && (
                <button
                  type="button"
                  className="cfg-button"
                  aria-label={`Move to a connection profile: ${r.name}`}
                  aria-expanded={moving === r.k}
                  onClick={() => {
                    setWarning(null);
                    setMoving(r.k);
                  }}
                >
                  Move to a connection profile
                </button>
              )}
              <button
                type="button"
                className="cfg-button"
                aria-label={`Remove: ${withMarks(r.name) || "the new variable"}`}
                onClick={() => change(r.k, { removed: true })}
              >
                Remove
              </button>
              {moving === r.k && itemId !== null && (
                <MoveField
                  key={r.k}
                  name={r.name}
                  move={move}
                  onAsk={(profile) => move.run(() => configMoveKey(itemId, r.name, profile))}
                  onCancel={() => setMoving(null)}
                />
              )}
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
      {move.node}
      {warning !== null && (
        <p className="cfg-warn" role="status">
          <Text text={warning} />
        </p>
      )}
    </>
  );
}
