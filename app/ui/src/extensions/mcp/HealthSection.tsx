import { useId, useState } from "react";
import {
  extHealthPick,
  extHealthRemove,
  extHealthSetArgs,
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

const isDeclined = (e: unknown) =>
  typeof e === "object" && e !== null && (e as { code?: unknown }).code === "declined";

export const toLines = (text: string) => {
  const lines = text.replace(/\r/g, "").split("\n");
  while (lines.length > 0 && lines[lines.length - 1] === "") lines.pop();
  return lines;
};

export function HealthSection({ server, command, result, nowMs, jobs, onCommand }: Props) {
  const [editing, setEditing] = useState(false);
  const [args, setArgs] = useState("");
  const hint = useId();
  const field = useId();

  const fail = (e: unknown) => jobs.toast(isDeclined(e) ? "Cancelled" : errorText(e), "error");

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

  const save = async () => {
    if (!command) return;
    const next = toLines(args);
    try {
      await extHealthSetArgs(server, next);
      onCommand({ ...command, args: next });
      setEditing(false);
    } catch (e) {
      fail(e);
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
      <span className="mcp-mono">{[command.program, ...command.args].join(" ")}</span>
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
          </span>
          <div className="mcp-actions">
            <button type="button" className="dialog-button" data-variant="primary" onClick={save}>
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
