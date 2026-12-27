import { withMarks } from "../../changes/visible";
import type { HookRow } from "../types";
import type { OpenDrill } from "./drill";
import { Code, LEVEL_WORDS } from "./text";

export function HookRowView({ hook, open }: { hook: HookRow; open: OpenDrill }) {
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
      <div className="cfg-hook-line">
        <span className="cfg-level-word">{LEVEL_WORDS[hook.level]}</span>{" "}
        <span className="cfg-matcher">
          {hook.matcher === null ? "every" : <Code text={hook.matcher} />}
        </span>{" "}
        {label ?? <Code text={hook.command} />}
        {hook.timeout !== null && <span className="cfg-line"> {hook.timeout} s</span>}
        {!hook.on && <span className="cfg-state"> Off</span>}
      </div>
      <div className="cfg-actions">
        <button
          type="button"
          role="switch"
          aria-checked={hook.on}
          aria-label={`Hook runs: ${which}`}
          className="cfg-switch"
          disabled={!hook.editable}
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
          disabled={!hook.editable || !hook.on}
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
          disabled={!hook.editable}
          aria-label={`Remove hook: ${which}`}
          onClick={() => ask("remove", "Remove hook")}
        >
          Remove
        </button>
      </div>
    </li>
  );
}
