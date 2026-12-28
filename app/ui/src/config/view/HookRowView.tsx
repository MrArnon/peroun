import { useId } from "react";
import { withMarks } from "../../changes/visible";
import type { HookRow } from "../types";
import type { OpenDrill } from "./drill";
import { Code, FromPlugin, LEVEL_WORDS, Text } from "./text";

type Props = { hook: HookRow; open: OpenDrill; ruled: string | null };

export function HookRowView({ hook, open, ruled }: Props) {
  const line = useId();
  const why = ruled === null ? undefined : line;
  const locked = !hook.editable || why !== undefined;
  const label = hook.commandHidden && hook.command === "" ? "Hidden" : null;
  const ask = (kind: "edit" | "run" | "remove", title: string) =>
    open({ kind: "hook", title, request: { kind, hookId: hook.id } });
  const which = `${LEVEL_WORDS[hook.level]} ${withMarks(hook.event)} ${
    hook.matcher === null ? "every" : withMarks(hook.matcher)
  }`;
  return (
    <li
      className={hook.on ? "cfg-hook" : "cfg-hook cfg-hook-off"}
      data-key={`${hook.level}\n${hook.event}\n${hook.matcher ?? ""}\n${hook.command}`}
    >
      <span className="cfg-level-word">{LEVEL_WORDS[hook.level]}</span>{" "}
      <span className="cfg-matcher">
        {hook.matcher === null ? "every" : <Code text={hook.matcher} />}
      </span>{" "}
      {label ?? <Code text={hook.command} />}
      {hook.timeout !== null && <span className="cfg-line"> {hook.timeout} s</span>}
      {!hook.on && <span className="cfg-state"> Off</span>}{" "}
      {!hook.plugin && ruled !== null && (
        <p className="cfg-line" id={line}>
          <Text text={ruled} />
        </p>
      )}
      {hook.plugin ? (
        <FromPlugin id={hook.plugin} />
      ) : (
        <div className="cfg-actions">
          <button
            type="button"
            role="switch"
            aria-checked={hook.on}
            aria-label={`Hook runs: ${which}`}
            className="cfg-switch"
            disabled={locked}
            aria-describedby={why}
            onClick={() =>
              open({
                kind: "hook",
                title: hook.on ? "Turn the hook off" : "Turn the hook on",
                request: { kind: "switch", hookId: hook.id, on: !hook.on },
              })
            }
          />
          <button
            type="button"
            className="cfg-button"
            disabled={locked || !hook.on}
            aria-describedby={why}
            aria-label={`Edit hook: ${which}`}
            onClick={() => ask("edit", "Edit hook")}
          >
            Edit
          </button>
          <button
            type="button"
            className="cfg-button"
            disabled={!hook.runnable}
            aria-label={`Test run hook: ${which}`}
            onClick={() => ask("run", "Test run")}
          >
            Test run
          </button>
          <button
            type="button"
            className="cfg-button"
            disabled={locked}
            aria-describedby={why}
            aria-label={`Remove hook: ${which}`}
            onClick={() => ask("remove", "Remove hook")}
          >
            Remove
          </button>
        </div>
      )}
    </li>
  );
}
