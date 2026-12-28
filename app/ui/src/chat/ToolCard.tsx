import { lazy, Suspense, useState } from "react";
import { visibleText } from "../changes/visible";
import { Icon, type IconName } from "../ui/icons";
import { FileLink, useLinkable } from "./FileLink";
import type { ToolItem } from "./group";
import "./tool-card.css";

const DiffView = lazy(() => import("./DiffView").then((m) => ({ default: m.DiffView })));

function str(v: unknown): string {
  return typeof v === "string" ? v : "";
}

function record(v: unknown): Record<string, unknown> {
  return v && typeof v === "object" ? (v as Record<string, unknown>) : {};
}

function diffs(name: string, input: unknown): { oldText: string; newText: string }[] {
  const o = record(input);
  // Another agent may leave a diff out; then there is nothing to draw.
  if (name === "Edit" && (typeof o.old_string === "string" || typeof o.new_string === "string"))
    return [{ oldText: str(o.old_string), newText: str(o.new_string) }];
  if (name === "Write" && typeof o.content === "string")
    return [{ oldText: "", newText: o.content }];
  if (name === "MultiEdit" && Array.isArray(o.edits)) {
    return o.edits.map((e) => {
      const r = record(e);
      return { oldText: str(r.old_string), newText: str(r.new_string) };
    });
  }
  return [];
}

function summarize(input: unknown): string {
  const o = record(input);
  for (const k of ["command", "file_path", "pattern", "path", "url", "title"]) {
    if (typeof o[k] === "string") return o[k] as string;
  }
  return "";
}

function linkPath(input: unknown): string {
  const o = record(input);
  for (const k of ["file_path", "notebook_path", "path"]) {
    if (typeof o[k] === "string") return o[k] as string;
  }
  return "";
}

function stringify(input: unknown): string {
  try {
    return JSON.stringify(input, null, 2) ?? "";
  } catch {
    return "";
  }
}

const TOOL_ICONS: Record<string, IconName> = {
  Bash: "terminal",
  Read: "file",
  Write: "file",
  Edit: "file",
  MultiEdit: "file",
  Glob: "folder",
  LS: "folder",
  Grep: "search",
  Search: "search",
  Run: "terminal",
};

export type ToolStatus = "Running" | "Done" | "Failed";

export function toolStatus(item: ToolItem): ToolStatus {
  return item.result === null ? "Running" : item.result.isError ? "Failed" : "Done";
}

const STATUS_ICONS: Record<ToolStatus, IconName> = {
  Running: "spinner",
  Done: "check",
  Failed: "error",
};

export function StatusIcon({ status }: { status: ToolStatus }) {
  return (
    <span className={`tool-status tool-${status.toLowerCase()}`} role="img" aria-label={status}>
      <Icon name={STATUS_ICONS[status]} />
    </span>
  );
}

export function ToolCard({ item }: { item: ToolItem }) {
  const [open, setOpen] = useState(false);
  const edits = diffs(item.name, item.input);
  const path = str(record(item.input).file_path);
  const summary = summarize(item.input);
  const note = record(item.input).note;
  const target = linkPath(item.input) === summary ? summary : "";
  const epoch = item.result === null ? "running" : "done";
  const linked = useLinkable(target, epoch);
  return (
    <div className="tool-card">
      <div className="tool-row">
        <button
          type="button"
          className="tool-toggle"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          <Icon name={open ? "chevron-down" : "chevron-right"} />
          <Icon name={Object.hasOwn(TOOL_ICONS, item.name) ? TOOL_ICONS[item.name] : "dot"} />
          <span className="tool-name">{item.name}</span>
          {!linked && <span className="tool-summary">{visibleText(summary)}</span>}
        </button>
        {linked && (
          <span className="tool-summary">
            <FileLink text={target} epoch={epoch} />
          </span>
        )}
        {typeof note === "string" && (
          <span className="tool-summary tool-note">({visibleText(note)})</span>
        )}
        <StatusIcon status={toolStatus(item)} />
      </div>
      {edits.length > 0 && (
        <Suspense
          fallback={
            <div className="diff diff-line" role="status">
              Loading changes…
            </div>
          }
        >
          {edits.map((e, n) => (
            <DiffView
              // biome-ignore lint/suspicious/noArrayIndexKey: static, ordered edits
              key={n}
              path={path}
              epoch={epoch}
              oldText={e.oldText}
              newText={e.newText}
              lineNumbers={item.name === "Write"}
            />
          ))}
        </Suspense>
      )}
      {open && (
        <div className="tool-detail">
          {edits.length === 0 && (
            <>
              <div className="tool-label">Input</div>
              <pre className="card-input">{stringify(item.input)}</pre>
            </>
          )}
          {item.result ? (
            <>
              <div className="tool-label">{item.result.isError ? "Error output" : "Output"}</div>
              <pre className="card-input">{item.result.text}</pre>
            </>
          ) : (
            <div className="tool-label">No output yet</div>
          )}
        </div>
      )}
    </div>
  );
}
