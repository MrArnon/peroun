import { useId, useState } from "react";
import { MAX_EXTRA_DIRS, MAX_RULES, NO_BYPASS_LINE } from "../limits";
import type { SettingsEdit } from "../types";
import { MaskedValue } from "../view/text";
import { type Check, checkFolder, checkRule, valueAt } from "./checks";
import { ListField } from "./ListField";
import { draftEdit, type ListState, listOf } from "./list";
import type { BodyProps } from "./SettingsForm";

const LISTS: { key: string; title: string; check: Check; max: number }[] = [
  { key: "allow", title: "Allow", check: checkRule, max: MAX_RULES },
  { key: "ask", title: "Ask", check: checkRule, max: MAX_RULES },
  { key: "deny", title: "Deny", check: checkRule, max: MAX_RULES },
  { key: "additionalDirectories", title: "Extra folders", check: checkFolder, max: MAX_EXTRA_DIRS },
];
const MODES = [
  { value: "", label: "Not set" },
  { value: "default", label: "default" },
  { value: "acceptEdits", label: "acceptEdits" },
  { value: "plan", label: "plan" },
];
const MODE_PATH = ["permissions", "defaultMode"];

export function PermissionsForm({ view, footer }: BodyProps) {
  const group = useId();
  const [lists, setLists] = useState(() =>
    Object.fromEntries(LISTS.map((l) => [l.key, listOf(valueAt(view, ["permissions", l.key]))])),
  );
  const mode = valueAt(view, MODE_PATH);
  // null: a value the radios do not offer, shown as it is
  const initial =
    mode === undefined
      ? ""
      : mode.kind === "plain" && MODES.some((m) => m.value !== "" && m.value === mode.value)
        ? (mode.value as string)
        : null;
  const [chosen, setChosen] = useState(initial);

  const edits: SettingsEdit[] = [];
  let blocked = false;
  for (const l of LISTS) {
    const s = lists[l.key];
    if (!s) continue;
    const path = ["permissions", l.key];
    const pending = draftEdit(path, s, l.check);
    if (pending === "bad") blocked = true;
    edits.push(...s.ops, ...(pending && pending !== "bad" ? [pending] : []));
  }
  if (chosen !== null && chosen !== initial) {
    edits.push(
      chosen === ""
        ? { op: "remove", path: MODE_PATH }
        : { op: "set", path: MODE_PATH, value: chosen },
    );
  }

  return (
    <>
      {LISTS.map((l) => (
        <ListField
          key={l.key}
          title={l.title}
          path={["permissions", l.key]}
          state={lists[l.key] ?? null}
          set={(f) =>
            setLists((all) => ({ ...all, [l.key]: all[l.key] ? f(all[l.key] as ListState) : null }))
          }
          check={l.check}
          max={l.max}
          folders={l.key === "additionalDirectories"}
        />
      ))}
      <div className="cfg-group" role="radiogroup" aria-labelledby={`${group}-label`}>
        <h3 id={`${group}-label`}>Default mode</h3>
        {initial === null && mode && (
          <p className="cfg-line">
            Now <MaskedValue value={mode} />
          </p>
        )}
        {mode?.kind === "plain" && mode.value === "bypassPermissions" && (
          <p className="cfg-warn">{NO_BYPASS_LINE}</p>
        )}
        {MODES.map((m) => (
          <label key={m.value} className="cfg-choice">
            <input
              type="radio"
              name={group}
              value={m.value}
              checked={chosen === m.value}
              onChange={() => setChosen(m.value)}
            />
            {m.label}
          </label>
        ))}
      </div>
      {footer(edits, blocked)}
    </>
  );
}
