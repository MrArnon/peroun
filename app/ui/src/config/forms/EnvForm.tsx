import { useEffect, useId, useRef, useState } from "react";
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

// value: the row as read (null for a new row); replace: write-only text for a masked value;
// moved: the profile a saved move put the key in, so the row offers nothing more
type Row = {
  k: number;
  name: string;
  value: Masked | null;
  text: string;
  replace: string | null;
  removed: boolean;
  moved: string | null;
};

const shown = (v: Masked) =>
  v.kind === "plain" ? (typeof v.value === "string" ? v.value : JSON.stringify(v.value)) : "";

const nameError = (name: string, count: number) =>
  count === 0 || count > MAX_PROFILE_NAME_CHARS
    ? `1 to ${MAX_PROFILE_NAME_CHARS} characters`
    : /\p{Cc}/u.test(name)
      ? "No control characters"
      : null;

function MoveField({
  id,
  name,
  refusal,
  onAsk,
  onCancel,
}: {
  id: string;
  name: string;
  refusal: string | null;
  onAsk(profile: string): void;
  onCancel(): void;
}) {
  const [profile, setProfile] = useState("");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => input.current?.focus(), []);
  const count = Array.from(profile).length;
  const error = nameError(profile, count);
  return (
    <div className="cfg-move" id={id}>
      <label className="cfg-field">
        <span>Profile name</span>
        <input
          ref={input}
          className="cfg-input"
          value={profile}
          autoComplete="off"
          aria-invalid={profile !== "" && error !== null}
          aria-describedby={`${id}-count`}
          onChange={(e) => setProfile(e.target.value)}
        />
      </label>
      <span id={`${id}-count`} className={error !== null && count > 0 ? "cfg-error" : "cfg-count"}>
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
      {refusal !== null && (
        <p className="cfg-error" role="alert">
          <Text text={refusal} />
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
      moved: null,
    })),
  );
  const [moving, setMoving] = useState<number | null>(null);
  const moveId = useId();
  // asked: the row whose move the core answered last, so its refusal shows on that field only
  const [asked, setAsked] = useState<{ k: number; profile: string } | null>(null);
  const [warning, setWarning] = useState<string | null>(null);
  const [refocus, setRefocus] = useState<number | null>(null);
  const targets = useRef(new Map<number, HTMLElement>());
  const target = (k: number) => (el: HTMLElement | null) => {
    if (el) targets.current.set(k, el);
  };
  const close = (k: number) => {
    setMoving(null);
    setAsked(null);
    setRefocus(k);
  };
  const move = useReview((saved, _itemId, line) => {
    if (!saved || asked === null) return;
    const { k, profile } = asked;
    setRows((all) => all.map((r) => (r.k === k ? { ...r, moved: profile, replace: null } : r)));
    close(k);
    setWarning(line ?? null);
  });
  useEffect(() => {
    if (refocus === null) return;
    targets.current.get(refocus)?.focus();
    setRefocus(null);
  }, [refocus]);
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
  const listed = rows.filter((r) => !r.removed);
  const live = listed.filter((r) => r.moved === null);

  const edits: SettingsEdit[] = [];
  const errors = new Map<number, string>();
  for (const r of rows) {
    const path = ["env", r.name];
    if (r.moved !== null) continue;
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
        {listed.map((r) => {
          if (r.moved !== null) {
            return (
              <li key={r.k} className="cfg-list-row">
                <Code text={r.name} />
                {r.value && <MaskedValue value={r.value} />}
                <span className="cfg-line" tabIndex={-1} ref={target(r.k)}>
                  Moved to the connection profile <Code text={r.moved} />
                </span>
              </li>
            );
          }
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
                  ref={target(r.k)}
                  className="cfg-button"
                  aria-label={`Move to a connection profile: ${r.name}`}
                  aria-expanded={moving === r.k}
                  aria-controls={moving === r.k ? `${moveId}-${r.k}` : undefined}
                  onClick={() => {
                    setWarning(null);
                    setAsked(null);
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
                  id={`${moveId}-${r.k}`}
                  name={r.name}
                  refusal={asked?.k === r.k ? move.error : null}
                  onAsk={(profile) => {
                    if (move.run(() => configMoveKey(itemId, r.name, profile))) {
                      setAsked({ k: r.k, profile });
                    }
                  }}
                  onCancel={() => close(r.k)}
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
              {
                k: all.length,
                name: "",
                value: null,
                text: "",
                replace: null,
                removed: false,
                moved: null,
              },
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
