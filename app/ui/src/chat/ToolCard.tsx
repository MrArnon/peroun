import { DiffView } from "./DiffView";
import type { ChatItem } from "./reducer";

type ToolItem = Extract<ChatItem, { kind: "tool" }>;

function str(v: unknown): string {
  return typeof v === "string" ? v : "";
}

function record(v: unknown): Record<string, unknown> {
  return v && typeof v === "object" ? (v as Record<string, unknown>) : {};
}

function diffs(name: string, input: unknown): { oldText: string; newText: string }[] {
  const o = record(input);
  if (name === "Edit") return [{ oldText: str(o.old_string), newText: str(o.new_string) }];
  if (name === "Write") return [{ oldText: "", newText: str(o.content) }];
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
  for (const k of ["command", "file_path", "pattern", "path", "url"]) {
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

export function ToolCard({ item }: { item: ToolItem }) {
  const edits = diffs(item.name, item.input);
  const status = item.result === null ? "Running" : item.result.isError ? "Error" : "Done";
  return (
    <div className="card tool-card">
      <div className="card-title">
        <span>{item.name}</span> <span>{summarize(item.input)}</span> <span>{status}</span>
      </div>
      {edits.length > 0 ? (
        edits.map((e, n) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: static, ordered edits
          <DiffView key={n} oldText={e.oldText} newText={e.newText} />
        ))
      ) : (
        <details>
          <summary>Input</summary>
          <pre className="card-input">{stringify(item.input)}</pre>
        </details>
      )}
      {item.result && (
        <details>
          <summary>{item.result.isError ? "Error output" : "Output"}</summary>
          <pre className="card-input">{item.result.text}</pre>
        </details>
      )}
    </div>
  );
}
