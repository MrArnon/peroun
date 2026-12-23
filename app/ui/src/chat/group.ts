import type { ChatItem } from "./reducer";

export type ToolItem = Extract<ChatItem, { kind: "tool" }>;

export type RenderRow = { kind: "item"; item: ChatItem } | { kind: "readGroup"; items: ToolItem[] };

const READ_ONLY = new Set(["Read", "Glob", "Grep", "LS"]);

const itemRows = new WeakMap<ChatItem, RenderRow>();
const groupRows = new WeakMap<ToolItem, Extract<RenderRow, { kind: "readGroup" }>>();
const byInput = new WeakMap<ChatItem[], RenderRow[]>();

export function isReadOnly(item: ChatItem): item is ToolItem {
  return item.kind === "tool" && READ_ONLY.has(item.name);
}

// An assistant message that only carried tool calls shows nothing, so it neither renders nor
// splits a run of reads.
function isEmptyAssistant(item: ChatItem): boolean {
  return item.kind === "assistant" && !item.streaming && item.text === "" && item.thinking === "";
}

function itemRow(item: ChatItem): RenderRow {
  let row = itemRows.get(item);
  if (!row) {
    row = { kind: "item", item };
    itemRows.set(item, row);
  }
  return row;
}

// Rows are reused while their items are unchanged, so memoized rows skip re-rendering.
function groupRow(items: ToolItem[]): RenderRow {
  const cached = groupRows.get(items[0]);
  if (
    cached &&
    cached.items.length === items.length &&
    cached.items.every((t, i) => t === items[i])
  )
    return cached;
  const row = { kind: "readGroup" as const, items };
  groupRows.set(items[0], row);
  return row;
}

export function groupItems(items: ChatItem[]): RenderRow[] {
  const known = byInput.get(items);
  if (known) return known;
  const rows: RenderRow[] = [];
  let run: ToolItem[] = [];
  const flush = () => {
    if (run.length > 1) rows.push(groupRow(run));
    else if (run.length === 1) rows.push(itemRow(run[0]));
    run = [];
  };
  for (const item of items) {
    if (isEmptyAssistant(item)) continue;
    if (isReadOnly(item)) {
      run.push(item);
      continue;
    }
    flush();
    rows.push(itemRow(item));
  }
  flush();
  byInput.set(items, rows);
  return rows;
}
