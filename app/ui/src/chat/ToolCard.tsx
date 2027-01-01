import { createContext, lazy, Suspense, useContext, useState, useSyncExternalStore } from "react";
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

const lineCount = (text: string) => (text ? text.split(/\r?\n/).length : 0);

export function changeCounts(
  name: string,
  input: unknown,
): { added: number; removed: number; lines: number | null } | null {
  const list = diffs(name, input);
  if (!list.length) return null;
  const sum = (side: "oldText" | "newText") => list.reduce((n, d) => n + lineCount(d[side]), 0);
  return name === "Write"
    ? { added: 0, removed: 0, lines: sum("newText") }
    : { added: sum("newText"), removed: sum("oldText"), lines: null };
}

const linesWord = (n: number) => `${n} line${n === 1 ? "" : "s"}`;

export function FileDiffs({ name, input, epoch }: { name: string; input: unknown; epoch: string }) {
  const path = str(record(input).file_path);
  return (
    <Suspense
      fallback={
        <div className="diff diff-line" role="status">
          Loading changes…
        </div>
      }
    >
      {diffs(name, input).map((e, n) => (
        <DiffView
          // biome-ignore lint/suspicious/noArrayIndexKey: static, ordered edits
          key={n}
          path={path}
          epoch={epoch}
          oldText={e.oldText}
          newText={e.newText}
          lineNumbers={name === "Write"}
        />
      ))}
    </Suspense>
  );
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

// The fold state lives here, in the first chunk; the setting and the turn action load later.
export const UNFOLDED_KEY = "peroun.tools.unfolded";

export function unfoldedByDefault(): boolean {
  try {
    return localStorage.getItem(UNFOLDED_KEY) === "true";
  } catch {
    return false;
  }
}

type Turn = { open: boolean; n: number };

// Set by each turn's action for the window's life; n counts the actions.
export const turns = new Map<string, Turn>();
export const turnCalls = new Set<() => void>();

const subscribe = (call: () => void) => {
  turnCalls.add(call);
  return () => turnCalls.delete(call);
};

export const useTurn = (turnKey: string) =>
  useSyncExternalStore(subscribe, () => turns.get(turnKey));

/** The row's turn, until its first action undefined. */
export const TurnFold = createContext<Turn | undefined>(undefined);

/** A row's open state: its own toggle, until its turn's next action. */
export function useFold(): [boolean, () => void] {
  const turn = useContext(TurnFold);
  const [own, setOwn] = useState(() => ({ open: turn?.open ?? unfoldedByDefault(), n: turn?.n }));
  const open = (turn && own.n !== turn.n ? turn : own).open;
  return [open, () => setOwn({ open: !open, n: turn?.n })];
}

export function ToolCard({ item }: { item: ToolItem }) {
  const [open, toggle] = useFold();
  const counts = changeCounts(item.name, item.input);
  const size =
    counts &&
    (counts.lines === null
      ? [
          `+${counts.added} −${counts.removed}`,
          `${linesWord(counts.added)} added, ${counts.removed} removed`,
        ]
      : [linesWord(counts.lines), linesWord(counts.lines)]);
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
          aria-label={!linked && summary ? `${item.name} ${visibleText(summary)}` : undefined}
          title={size?.[1]}
          onClick={toggle}
        >
          <Icon name={open ? "chevron-down" : "chevron-right"} />
          <Icon name={Object.hasOwn(TOOL_ICONS, item.name) ? TOOL_ICONS[item.name] : "dot"} />
          <span className="tool-name" title={item.name}>
            {item.name}
          </span>
          {!linked && <span className="tool-summary">{visibleText(summary)}</span>}
        </button>
        {linked && (
          <span className="tool-summary">
            <FileLink text={target} epoch={epoch} />
          </span>
        )}
        {size && <span className="tool-summary tool-counts">{size[0]}</span>}
        {typeof note === "string" && (
          <span className="tool-summary tool-note">({visibleText(note)})</span>
        )}
        <StatusIcon status={toolStatus(item)} />
      </div>
      {open && (
        <div className="tool-detail">
          {counts ? (
            <FileDiffs name={item.name} input={item.input} epoch={epoch} />
          ) : (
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
