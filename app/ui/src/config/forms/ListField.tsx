import { useId, useState } from "react";
import { withMarks } from "../../changes/visible";
import { configPickFolder } from "../configApi";
import { MASK } from "../limits";
import { Code, errorText, Text } from "../view/text";
import type { Check } from "./checks";
import { type Draft, type ListState, masked, move, removeAt, settle } from "./list";

type Props = {
  title: string;
  path: string[];
  state: ListState | null;
  set(f: (s: ListState) => ListState): void;
  check: Check;
  max: number;
  folders?: boolean;
};

export function ListField({ title, path, state, set, check, max, folders }: Props) {
  const heading = useId();
  const [pickError, setPickError] = useState<string | null>(null);
  const word = folders ? "folder" : "rule";
  const act = (f: (s: ListState) => ListState) =>
    set((s) => {
      const settled = settle(path, s, check);
      return settled ? f(settled) : s;
    });
  const draft = (d: Draft) => act((s) => ({ ...s, draft: d }));
  const pick = () => {
    setPickError(null);
    configPickFolder().then(
      (text) =>
        text !== null &&
        act((s) => {
          const filled = { ...s, draft: { at: null, text, replace: false } };
          return settle(path, filled, check) ?? filled;
        }),
      (e: unknown) => setPickError(errorText(e)),
    );
  };
  if (state === null) {
    return (
      <section className="cfg-group" aria-labelledby={heading}>
        <h3 id={heading}>{title}</h3>
        <p className="cfg-line">Hidden; replace it outside the forms</p>
      </section>
    );
  }
  const d = state.draft;
  const error = (d && d.text !== "" ? check(d.text) : null) ?? pickError;
  const field = (
    <input
      className="cfg-input"
      aria-label={folders ? "Folder path" : d?.replace ? "Replacement rule" : "Rule"}
      value={d?.text ?? ""}
      onChange={(e) => {
        const text = e.target.value;
        set((s) => (s.draft ? { ...s, draft: { ...s.draft, text } } : s));
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          set((s) => settle(path, s, check) ?? s);
        } else if (e.key === "Escape") {
          e.stopPropagation();
          set((s) => ({ ...s, draft: null }));
        }
      }}
    />
  );
  const last = state.items.length - 1;
  const button = (label: string, onClick: () => void, disabled = false, name?: string) => (
    <button
      type="button"
      className="cfg-button"
      disabled={disabled}
      aria-label={name && `${label}: ${name}`}
      onClick={onClick}
    >
      {label}
    </button>
  );
  return (
    <section className="cfg-group" aria-labelledby={heading}>
      <h3 id={heading}>{title}</h3>
      <ul className="cfg-list">
        {state.items.map((item, i) => {
          const name = item.v === MASK ? `hidden ${word} ${i + 1}` : withMarks(item.v);
          return (
            <li key={item.k} className="cfg-list-row">
              {d?.at === i ? (
                field
              ) : item.v === MASK ? (
                <span className="cfg-hidden">Hidden</span>
              ) : (
                <Code text={item.v} />
              )}
              <span className="cfg-actions">
                {!folders &&
                  (masked(item)
                    ? button(
                        "Replace rule",
                        () => draft({ at: i, text: "", replace: true }),
                        false,
                        name,
                      )
                    : button(
                        "Edit",
                        () => draft({ at: i, text: item.v, replace: false }),
                        false,
                        name,
                      ))}
                {button("Remove", () => act((s) => removeAt(path, s, i)), false, name)}
                {!folders &&
                  button("Move up", () => act((s) => move(path, s, i, i - 1)), i === 0, name)}
                {!folders &&
                  button("Move down", () => act((s) => move(path, s, i, i + 1)), i === last, name)}
              </span>
            </li>
          );
        })}
        {d?.at === null && <li className="cfg-list-row">{field}</li>}
      </ul>
      {error !== null && (
        <p className="cfg-error" role="alert">
          <Text text={error} />
        </p>
      )}
      <div className="cfg-actions">
        {button(
          `Add ${word}`,
          () => draft({ at: null, text: "", replace: false }),
          state.items.length >= max,
        )}
        {folders && button("Choose folder…", pick, state.items.length >= max)}
      </div>
    </section>
  );
}
