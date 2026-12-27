import { type ReactNode, useId, useState } from "react";
import { configHookEdit } from "../configApi";
import {
  HOOK_EVENTS,
  MASK,
  MAX_COMMAND_CHARS,
  MAX_HOOK_TIMEOUT_S,
  MAX_MATCHER_CHARS,
} from "../limits";
import type { ConfigOverview, ConfigTarget, HookRequest, HookRow, Level } from "../types";
import { Code, LEVEL_WORDS, targetOf, writableLevels } from "../view/text";
import { useHookReview } from "./review";

// add: the level asked for first and the event to start at; null when editing hookId
type Props = {
  add: Extract<HookRequest, { kind: "add" }> | null;
  hookId: string | null;
  overview: ConfigOverview;
  onDone(saved: boolean): void;
};

const HIDDEN_LINE = "Hidden; leave empty to keep the command, or type a new one in full";
const n = (v: number) => v.toLocaleString("en-US");
const matchersOf = (event: string) => HOOK_EVENTS.find((e) => e.event === event)?.matchers;

function commandError(text: string, keep: boolean): string | null {
  if (text === "") return keep ? null : "Type a command";
  if (text.includes(MASK)) return "Type the command in full";
  if (text.includes("\0")) return "Remove the NUL character";
  return [...text].length > MAX_COMMAND_CHARS ? `At most ${n(MAX_COMMAND_CHARS)} characters` : null;
}

const timeoutError = (text: string) =>
  text === "" || (/^\d{1,5}$/.test(text) && Number(text) >= 1 && Number(text) <= MAX_HOOK_TIMEOUT_S)
    ? null
    : `A whole number of seconds from 1 to ${n(MAX_HOOK_TIMEOUT_S)}`;

export function HookForm({ add, hookId, overview, onDone }: Props) {
  const row = hookId === null ? null : overview.hooks.find((h) => h.id === hookId);
  if (row === undefined) return <p className="cfg-line">This hook is no longer listed</p>;
  if (row && !row.editable) return <p className="cfg-line">This hook is not edited here</p>;
  const levels = writableLevels(overview);
  const first = add?.target.level;
  const ordered =
    first && levels.includes(first) ? [first, ...levels.filter((l) => l !== first)] : levels;
  if (!row && ordered.length === 0) return <p className="cfg-line">No level can be written here</p>;
  return (
    <Form
      row={row}
      levels={ordered}
      event={add?.event ?? null}
      overview={overview}
      onDone={onDone}
    />
  );
}

type FormProps = {
  row: HookRow | null;
  levels: Level[];
  event: string | null;
  overview: ConfigOverview;
  onDone(saved: boolean): void;
};

function Form({ row, levels, event: asked, overview, onDone }: FormProps) {
  const ids = useId();
  const [level, setLevel] = useState<Level>(row?.level ?? (levels[0] as Level));
  const [event, setEvent] = useState(row?.event ?? asked ?? (HOOK_EVENTS[0]?.event as string));
  const [matcher, setMatcher] = useState("");
  const keep = row?.commandHidden ?? false;
  const [command, setCommand] = useState(row && !keep ? row.command : "");
  const [timeout, setTimeoutText] = useState(row?.timeout?.toString() ?? "");
  const review = useHookReview(onDone, true);
  const suggestions = matchersOf(event) ?? [];
  const hasMatcher = !row && suggestions.length > 0;
  const errors = {
    matcher:
      hasMatcher && [...matcher].length > MAX_MATCHER_CHARS
        ? `At most ${n(MAX_MATCHER_CHARS)} characters`
        : null,
    command: commandError(command, keep),
    timeout: timeoutError(timeout),
  };
  const blocked = Object.values(errors).some((e) => e !== null);
  const target: ConfigTarget = targetOf(overview, row?.level ?? level);
  const send = () =>
    configHookEdit(
      target,
      {
        event,
        matcher: row ? row.matcher : hasMatcher && matcher !== "" ? matcher : null,
        command: keep && command === "" ? null : command,
        timeout: timeout === "" ? null : Number(timeout),
      },
      row?.id ?? null,
    );
  const field = (
    key: string,
    label: string,
    control: ReactNode,
    error: string | null,
    hint?: string,
  ) => (
    <div className="cfg-field">
      <label htmlFor={`${ids}-${key}`}>{label}</label>
      {control}
      {hint && (
        <span id={`${ids}-${key}-hint`} className="cfg-line">
          {hint}
        </span>
      )}
      {error !== null && (
        <span id={`${ids}-${key}-error`} className="cfg-error">
          {error}
        </span>
      )}
    </div>
  );
  const described = (key: string, error: string | null, hint?: string) => ({
    id: `${ids}-${key}`,
    "aria-invalid": error !== null,
    "aria-describedby":
      [hint && `${ids}-${key}-hint`, error !== null && `${ids}-${key}-error`]
        .filter(Boolean)
        .join(" ") || undefined,
  });
  const hint = keep ? HIDDEN_LINE : undefined;
  return (
    <div className="cfg-form cfg-hook-form">
      {row ? (
        <>
          <dl className="cfg-hook-facts">
            <dt>Level</dt>
            <dd>{LEVEL_WORDS[row.level]}</dd>
            <dt>Event</dt>
            <dd>
              <Code text={row.event} />
            </dd>
            <dt>Matcher</dt>
            <dd>{row.matcher === null ? "every" : <Code text={row.matcher} />}</dd>
          </dl>
          <p className="cfg-line">To move a hook, add a new one and remove this one</p>
        </>
      ) : (
        <>
          {field(
            "level",
            "Level",
            <select
              {...described("level", null)}
              value={level}
              onChange={(e) => setLevel(e.target.value as Level)}
            >
              {levels.map((l) => (
                <option key={l} value={l}>
                  {LEVEL_WORDS[l]}
                </option>
              ))}
            </select>,
            null,
          )}
          {field(
            "event",
            "Event",
            <select
              {...described("event", null)}
              value={event}
              onChange={(e) => setEvent(e.target.value)}
            >
              {HOOK_EVENTS.map((e) => (
                <option key={e.event} value={e.event}>
                  {e.event}
                </option>
              ))}
            </select>,
            null,
          )}
        </>
      )}
      {hasMatcher &&
        field(
          "matcher",
          "Matcher (empty: every)",
          <>
            <input
              {...described("matcher", errors.matcher)}
              className="cfg-code-field"
              list={`${ids}-list`}
              value={matcher}
              spellCheck={false}
              onChange={(e) => setMatcher(e.target.value)}
            />
            <datalist id={`${ids}-list`}>
              {suggestions.map((s) => (
                <option key={s} value={s} />
              ))}
            </datalist>
          </>,
          errors.matcher,
        )}
      {field(
        "command",
        "Command",
        <textarea
          {...described("command", errors.command, hint)}
          className="cfg-code-field"
          rows={4}
          value={command}
          spellCheck={false}
          onChange={(e) => setCommand(e.target.value)}
        />,
        errors.command,
        hint,
      )}
      {field(
        "timeout",
        "Timeout in seconds (empty: the agent's default)",
        <input
          {...described("timeout", errors.timeout)}
          inputMode="numeric"
          value={timeout}
          onChange={(e) => setTimeoutText(e.target.value)}
        />,
        errors.timeout,
      )}
      <p className="cfg-line">After the review, a system dialog asks you to confirm the command</p>
      <div className="cfg-actions">
        <button
          type="button"
          className="cfg-button"
          disabled={blocked}
          onClick={() => !blocked && review.start([send])}
        >
          Review
        </button>
      </div>
      {review.node}
    </div>
  );
}
