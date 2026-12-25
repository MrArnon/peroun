import { useId, useState } from "react";
import {
  extHealthPick,
  extHealthRemove,
  extHealthSetArgs,
  extHealthSettings,
  type HealthCommand,
  type HealthResult,
} from "../api";
import type { Jobs } from "../parts/jobs";
import { ago } from "./status";

type Props = {
  server: string;
  command: HealthCommand | undefined;
  result: HealthResult | undefined;
  nowMs: number;
  jobs: Jobs;
  onCommand: (command: HealthCommand | null) => void;
};

const errorText = (e: unknown) =>
  typeof e === "object" && e !== null && typeof (e as { message?: unknown }).message === "string"
    ? (e as { message: string }).message
    : "That did not work.";

const codeOf = (e: unknown) =>
  typeof e === "object" && e !== null ? (e as { code?: unknown }).code : undefined;

/** The core's mask for a secret-looking part of an argument. */
export const MASK = "•••";
const isHidden = (arg: string) => arg.includes(MASK);
export const READ_BACK =
  "The arguments were saved, but could not be read back; the last ones read are shown.";
export const RETYPE = `Enter the hidden arguments again: replace each ${MASK} with its value.`;

export const toLines = (text: string) => {
  const lines = text.replace(/\r/g, "").split("\n");
  while (lines.length > 0 && lines[lines.length - 1] === "") lines.pop();
  return lines;
};

export function HealthSection({ server, command, result, nowMs, jobs, onCommand }: Props) {
  const [editing, setEditing] = useState(false);
  const [args, setArgs] = useState("");
  const [refused, setRefused] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const hint = useId();
  const field = useId();
  const hidden = command?.args.some(isHidden) ?? false;

  const fail = (e: unknown) =>
    jobs.toast(codeOf(e) === "declined" ? "Cancelled" : errorText(e), "error");

  const pick = async () => {
    try {
      const picked = await extHealthPick(server);
      if (picked) onCommand(picked);
    } catch (e) {
      fail(e);
    }
  };

  const remove = async () => {
    try {
      await extHealthRemove(server);
      setEditing(false);
      onCommand(null);
    } catch (e) {
      fail(e);
    }
  };

  // Arguments come redacted, so a mask left in place would replace the real value.
  const save = async () => {
    if (!command || saving) return;
    const next = toLines(args);
    if (next.some(isHidden)) {
      setRefused(RETYPE);
      return;
    }
    setSaving(true);
    try {
      await extHealthSetArgs(server, next);
    } catch (e) {
      if (codeOf(e) === "invalidInput") setRefused(errorText(e));
      else fail(e);
      return;
    } finally {
      setSaving(false);
    }
    setEditing(false);
    setRefused(null);
    // Only the core can say which parts to hide, so a failed read keeps the last view it gave.
    try {
      const saved = (await extHealthSettings()).commands[server];
      if (saved) onCommand(saved);
    } catch (e) {
      jobs.toast(`${READ_BACK} ${errorText(e)}`, "error");
    }
  };

  if (!command) {
    return (
      <div className="mcp-section-body">
        <span className="mcp-muted">None</span>
        <button type="button" className="dialog-button" onClick={pick}>
          Add a health command…
        </button>
      </div>
    );
  }

  return (
    <div className="mcp-section-body">
      <span className="mcp-mono">
        {command.program}
        {command.args.map((a, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: arguments repeat and keep their order.
          <span key={i}>
            {" "}
            {a}
            {isHidden(a) && <span className="mcp-hidden"> (hidden)</span>}
          </span>
        ))}
      </span>
      {hidden && <span className="mcp-hint">{MASK} marks a hidden part of an argument.</span>}
      {result && (
        <span className="mcp-muted">
          last run: {result.healthy ? "healthy" : "failed"}
          {result.line ? `, ${result.line}` : ""}, {ago(result.ranAtMs, nowMs)}
        </span>
      )}
      <div className="mcp-actions">
        <button type="button" className="dialog-button" onClick={pick}>
          Change program…
        </button>
        <button
          type="button"
          className="dialog-button"
          aria-expanded={editing}
          onClick={() => {
            setArgs(command.args.join("\n"));
            setRefused(null);
            setEditing((v) => !v);
          }}
        >
          Arguments…
        </button>
        <button
          type="button"
          className="dialog-button"
          aria-label="Remove health command"
          onClick={remove}
        >
          Remove
        </button>
      </div>
      {editing && (
        <div className="mcp-field">
          <label htmlFor={field}>Arguments, one per line</label>
          <textarea
            id={field}
            rows={3}
            spellCheck={false}
            aria-describedby={hint}
            value={args}
            onChange={(e) => setArgs(e.target.value)}
          />
          <span id={hint} className="mcp-hint">
            Do not put secrets in the arguments.
            {hidden &&
              ` Saving needs each ${MASK} typed again; these arguments are stored in clear.`}
          </span>
          {refused && (
            <p className="mcp-error" role="alert">
              {refused}
            </p>
          )}
          <div className="mcp-actions">
            <button
              type="button"
              className="dialog-button"
              data-variant="primary"
              aria-disabled={saving || undefined}
              aria-busy={saving || undefined}
              onClick={save}
            >
              Save arguments
            </button>
            <button type="button" className="dialog-button" onClick={() => setEditing(false)}>
              Cancel
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
