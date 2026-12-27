import { createDeltaBuffer } from "../claude/deltas.js";
import type { AgentEvent, Block } from "../protocol.js";
import {
  type Diff,
  decodeChunk,
  decodeCommands,
  decodeFirstLocation,
  decodeKind,
  decodeModeId,
  decodeNotice,
  decodePlan,
  decodeRawInput,
  decodeTitle,
  decodeToolContent,
  decodeToolId,
  decodeUsage,
  isObject,
  resultText,
} from "./decode.js";
import { clean, cut, cutBytes } from "./limits.js";
import {
  EVENT_CLASS,
  MAX_CALL_DIFF_BYTES,
  MAX_DIFF_BYTES,
  MAX_EVENT_BYTES,
  MAX_INFO_CHARS,
  MAX_PERIOD_EVENT_BYTES,
  MAX_PERIOD_EVENTS,
  MAX_PERIOD_TEXT_BYTES,
  MAX_PERIOD_TOOL_CALLS,
  MAX_PERIOD_TOOL_STATE_BYTES,
  MAX_TOOL_UPDATES_PER_CALL,
  TEXT,
} from "./types.js";

const CONTROL: ReadonlySet<string> = new Set(EVENT_CLASS.control);
const STATE: ReadonlySet<string> = new Set(EVENT_CLASS.state);
/** Bulk kinds the event count leaves out: only the byte budget drops them. */
const TEXT_KINDS: ReadonlySet<string> = new Set(["textDelta", "assistantMessage"]);

export const eventBytes = (e: AgentEvent) => Buffer.byteLength(JSON.stringify(e));

export type Gate = {
  send(e: AgentEvent): void;
  /** Sends the held state events, the latest of each kind. */
  flushHeld(): void;
  /** Events counted and not sent this period. */
  counted(): number;
  newPeriod(): void;
};

/** The period budgets every event of a session passes before `emit`. */
export function createGate(emit: (e: AgentEvent) => void): Gate {
  let bytes = 0;
  let events = 0;
  let dropping = false;
  let overSent = false;
  let tooLargeSent = false;
  let counted = 0;
  const held = new Map<string, AgentEvent>();

  const control = (e: AgentEvent) => {
    let out = e;
    let size = eventBytes(out);
    if (out.kind === "permissionRequest" && size > MAX_EVENT_BYTES) {
      const input = out.input as Record<string, unknown> | null;
      out = { ...out, input: { title: input?.title, kind: input?.kind } };
      size = eventBytes(out);
    }
    bytes += size;
    emit(out);
  };
  const drop = () => {
    counted++;
    dropping = true;
    if (overSent) return;
    overSent = true;
    control({ kind: "notice", text: TEXT.overBudget });
  };
  const tooLarge = () => {
    counted++;
    if (tooLargeSent) return;
    tooLargeSent = true;
    control({ kind: "notice", text: TEXT.eventTooLarge });
  };
  const measured = (e: AgentEvent) => {
    const size = eventBytes(e);
    if (size > MAX_EVENT_BYTES) {
      tooLarge();
      return;
    }
    bytes += size;
    if (!TEXT_KINDS.has(e.kind)) events++;
    emit(e);
  };

  return {
    send(e) {
      if (CONTROL.has(e.kind)) return control(e);
      const state = STATE.has(e.kind);
      if (!state && dropping) return drop();
      const overBytes = bytes > MAX_PERIOD_EVENT_BYTES;
      const overCount = events >= MAX_PERIOD_EVENTS && !TEXT_KINDS.has(e.kind);
      if (state && (overBytes || overCount)) {
        held.set(e.kind, e);
        return;
      }
      if (overBytes || overCount) return drop();
      measured(e);
    },
    flushHeld() {
      const out = [...held.values()];
      held.clear();
      for (const e of out) {
        const size = eventBytes(e);
        if (size > MAX_EVENT_BYTES) tooLarge();
        else {
          bytes += size;
          emit(e);
        }
      }
    },
    counted: () => counted,
    newPeriod() {
      bytes = 0;
      events = 0;
      dropping = overSent = tooLargeSent = false;
      counted = 0;
      held.clear();
    },
  };
}

export type Pipe = { push(e: AgentEvent): void; flush(): void; gate: Gate };

/** Room a joined delta's JSON leaves for the event around its text. */
const DELTA_ROOM = 4_096;
const jsonBytes = (text: string) => Buffer.byteLength(JSON.stringify(text));

/** The delta buffer, joining deltas only while the joined event stays under the byte limit. */
export function createPipe(emit: (e: AgentEvent) => void): Pipe {
  const gate = createGate(emit);
  const deltas = createDeltaBuffer(gate.send);
  let key = "";
  let joined = 0;
  const flush = () => {
    deltas.flush();
    key = "";
    joined = 0;
  };
  return {
    push(e) {
      if (e.kind !== "textDelta") {
        flush();
        gate.send(e);
        return;
      }
      const k = `${e.thinking === true}:${e.messageId}`;
      const size = jsonBytes(e.text);
      if (k !== key || joined + size > MAX_EVENT_BYTES - DELTA_ROOM) flush();
      key = k;
      joined += size;
      deltas.push(e);
    },
    flush,
    gate,
  };
}

/** `text` in pieces whose events, as `make` builds them, each stay under the byte limit. */
export function splitText(text: string, make: (piece: string) => AgentEvent): string[] {
  const pieces: string[] = [];
  let rest = text;
  while (rest !== "") {
    let piece = cutBytes(rest, MAX_EVENT_BYTES);
    let size = eventBytes(make(piece));
    while (size > MAX_EVENT_BYTES && piece.length > 1) {
      // Shrink from the piece's own size: the budget can be far above what `rest` holds.
      const held = Buffer.byteLength(piece);
      const budget = Math.min(held - 1, Math.floor((held * MAX_EVENT_BYTES) / size) - DELTA_ROOM);
      piece = cutBytes(rest, Math.max(1, budget));
      size = eventBytes(make(piece));
    }
    if (piece === "") piece = rest.slice(0, 1);
    pieces.push(piece);
    rest = rest.slice(piece.length);
  }
  return pieces;
}

type DiffChoice = {
  filePath: string | null;
  kept: Diff[];
  bytes: number;
  escaped: number;
  tooLarge: boolean;
  others: number;
};

const NO_DIFFS: DiffChoice = {
  filePath: null,
  kept: [],
  bytes: 0,
  escaped: 0,
  tooLarge: false,
  others: 0,
};

/**
 * Room a tool event leaves beside its diffs' escaped text: the title, path, raw input (escaped
 * once more) and the event around them. Escaping can grow a diff up to six times.
 */
const TOOL_EVENT_ROOM = 262_144;
const escapedBytes = (text: string | null) => (text === null ? 0 : jsonBytes(text) - 2);

/** The diffs of the first diff's path that fit every byte limit, in order. */
function chooseDiffs(diffs: Diff[], room: number): DiffChoice {
  const filePath = diffs[0]?.path ?? null;
  const kept: Diff[] = [];
  const others = new Set<string>();
  let bytes = 0;
  let escaped = 0;
  let tooLarge = false;
  for (const d of diffs) {
    if (d.path !== filePath) {
      others.add(d.path);
      continue;
    }
    const old = d.oldText === null ? 0 : Buffer.byteLength(d.oldText);
    const fresh = Buffer.byteLength(d.newText);
    const total = bytes + old + fresh;
    const fits =
      old <= MAX_DIFF_BYTES &&
      fresh <= MAX_DIFF_BYTES &&
      total <= MAX_CALL_DIFF_BYTES &&
      total <= room;
    const grown = fits ? escaped + escapedBytes(d.oldText) + escapedBytes(d.newText) : 0;
    if (!fits || grown > MAX_EVENT_BYTES - TOOL_EVENT_ROOM) {
      tooLarge = true;
      continue;
    }
    kept.push(d);
    bytes = total;
    escaped = grown;
  }
  return { filePath, kept, bytes, escaped, tooLarge, others: others.size };
}

const diffBytes = (d: Diff) =>
  (d.oldText === null ? 0 : Buffer.byteLength(d.oldText)) + Buffer.byteLength(d.newText);
const diffEscaped = (d: Diff) => escapedBytes(d.oldText) + escapedBytes(d.newText);

/** The card event as a tool call first sends it, the largest form a call's shape takes. */
const cardEvent = (id: string, s: Shape): AgentEvent => ({
  kind: "assistantMessage",
  messageId: `acp-tool-${id}`,
  blocks: [{ type: "toolUse", id, name: s.name, input: s.input }],
});

/** Room left for a permission card's or update's own fields beside the card's shape. */
const CARD_MARGIN = 1_024;
const CARD_LIMIT = MAX_EVENT_BYTES - CARD_MARGIN;

/** An upper bound of the card's size: escaping writes at most 6 bytes per UTF-16 unit. */
function cardBound(c: Call): number {
  const units =
    2 * c.title.length +
    2 * c.id.length +
    (c.raw?.length ?? 0) +
    (c.diffs.filePath ?? c.location ?? "").length;
  return c.diffs.escaped + 6 * units + 64 * c.diffs.kept.length + 4_096;
}

/** Leaves out the last kept diffs, then the raw input, until the call's card fits one event. */
function fitCard(c: Call): void {
  if (cardBound(c) <= CARD_LIMIT) return;
  let over = eventBytes(cardEvent(c.id, shapeOf(c))) - CARD_LIMIT;
  while (over > 0) {
    const kept = [...c.diffs.kept];
    if (kept.length === 0) {
      if (c.raw === null) return;
      c.raw = null;
    } else {
      let freed = 0;
      while (kept.length > 0 && freed < over) freed += diffEscaped(kept.pop() as Diff);
      c.diffs = {
        ...c.diffs,
        kept,
        bytes: kept.reduce((n, d) => n + diffBytes(d), 0),
        escaped: kept.reduce((n, d) => n + diffEscaped(d), 0),
        tooLarge: true,
      };
    }
    over = eventBytes(cardEvent(c.id, shapeOf(c))) - CARD_LIMIT;
  }
}

const NAMES: ReadonlyMap<string, string> = new Map([
  ["read", "Read"],
  ["edit", "Edit"],
  ["delete", "Delete"],
  ["move", "Move"],
  ["search", "Search"],
  ["execute", "Run"],
  ["think", "Think"],
  ["fetch", "Fetch"],
  ["switch_mode", "Mode"],
]);

/** A title note as the card's `note` shows it: without the space and parentheses. */
const bare = (note: string) => note.trim().slice(1, -1);

type Call = {
  id: string;
  title: string;
  kind: string;
  location: string | null;
  diffs: DiffChoice;
  raw: string | null;
  result: string;
  status: CallStatus;
  /** What this call adds to the period's open calls' state. */
  bytes: number;
  updates: number;
  sent: Shape;
};

type Shape = { name: string; input: Record<string, unknown> };

/** Only whether a call has ended is kept, never the agent's own value. */
type CallStatus = "completed" | "failed" | "open" | undefined;
const statusOf = (v: unknown): CallStatus =>
  v === "completed" || v === "failed" ? v : v === undefined || v === null ? undefined : "open";

const blank = (id: string): Call => ({
  id,
  title: "",
  kind: "other",
  location: null,
  diffs: NO_DIFFS,
  raw: null,
  result: "",
  status: undefined,
  bytes: 0,
  updates: 0,
  sent: { name: "", input: {} },
});

function shapeOf(c: Call): Shape {
  const { kept, tooLarge, others } = c.diffs;
  const input: Record<string, unknown> = { title: c.title, kind: c.kind };
  const notes: string[] = [];
  if (tooLarge) notes.push(TEXT.diffTooLarge);
  if (others > 0) notes.push(TEXT.otherFiles(others));
  input.title = c.title + notes.join("");
  const filePath = c.diffs.filePath ?? c.location;
  if (filePath !== null) input.file_path = filePath;
  if (c.kind === "execute") input.command = c.title;
  let name = NAMES.get(c.kind) ?? "Tool";
  const [only] = kept;
  if (kept.length === 1 && only) {
    if (only.oldText === null) {
      name = "Write";
      input.content = only.newText;
    } else {
      name = "Edit";
      input.old_string = only.oldText;
      input.new_string = only.newText;
    }
  } else if (kept.length > 1) {
    name = "MultiEdit";
    input.edits = kept.map((d) => ({ old_string: d.oldText ?? "", new_string: d.newText }));
  }
  if (c.raw !== null) input.raw_input = c.raw;
  if (notes.length > 0) input.note = notes.map(bare).join("; ");
  return { name, input };
}

function same(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const ka = Object.keys(a);
  const kb = Object.keys(b);
  if (ka.length !== kb.length) return false;
  const ra = a as Record<string, unknown>;
  const rb = b as Record<string, unknown>;
  return ka.every((k) => Object.hasOwn(rb, k) && same(ra[k], rb[k]));
}

export type Mapper = {
  /** One `session/update`'s `update`. */
  update(u: unknown): void;
  /** Ends the open runs, then sends each open call's last state and frees every call. */
  endPeriod(): void;
  /** `replay`: text runs send no deltas, only their messages. */
  startPeriod(replay: boolean): void;
  /** Updates counted and not shown this period. */
  counted(): number;
  /** The cost in dollars the agent last gave this period. */
  cost(): number | undefined;
  /** A permission request's tool call as a card shows it; the known call is not changed. */
  shapeFor(toolCall: unknown): Shape;
};

type Run = { id: string; text: string[]; thinking: string[] };
type TextBlock = Extract<Block, { type: "text" | "thinking" }>;

/** Maps the agent's updates onto the chat's events, within one period's caps. */
export function createMapper(out: (e: AgentEvent) => void): Mapper {
  let period = 0;
  let runs = 0;
  let replay = true;
  let textBytes = 0;
  let replyCut = false;
  let callCount = 0;
  let tooManySent = false;
  let counted = 0;
  let cost: number | undefined;
  let state = 0;
  let agentRun: Run | null = null;
  let userRun: string[] | null = null;
  const calls = new Map<string, Call>();
  const kinds = new Set<string>();

  const keep = (text: string): string => {
    const size = Buffer.byteLength(text);
    let kept = text;
    if (textBytes + size > MAX_PERIOD_TEXT_BYTES) {
      kept = cutBytes(text, MAX_PERIOD_TEXT_BYTES - textBytes);
      if (!replyCut) {
        replyCut = true;
        out({ kind: "notice", text: TEXT.replyTooLong });
      }
    }
    textBytes += kept === text ? size : Buffer.byteLength(kept);
    return kept;
  };

  const endAgentRun = () => {
    const run = agentRun;
    agentRun = null;
    if (!run) return;
    const text = run.text.join("");
    const thinking = run.thinking.join("");
    const blocks: TextBlock[] = [];
    if (thinking !== "") blocks.push({ type: "thinking", text: thinking });
    if (text !== "") blocks.push({ type: "text", text });
    const whole: AgentEvent = { kind: "assistantMessage", messageId: run.id, blocks };
    if (eventBytes(whole) <= MAX_EVENT_BYTES) return out(whole);
    let n = 0;
    const idOf = (i: number) => (i === 1 ? run.id : `${run.id}-${i}`);
    for (const block of blocks) {
      const make = (piece: string, i: number): AgentEvent => ({
        kind: "assistantMessage",
        messageId: idOf(i),
        blocks: [{ type: block.type, text: piece }],
      });
      for (const piece of splitText(block.text, (p) => make(p, 1_000_000))) out(make(piece, ++n));
    }
  };

  const endUserRun = () => {
    const parts = userRun;
    userRun = null;
    if (!parts) return;
    const text = parts.join("");
    const make = (piece: string): AgentEvent => ({ kind: "userMessage", text: piece });
    if (eventBytes(make(text)) <= MAX_EVENT_BYTES) return out(make(text));
    for (const piece of splitText(text, make)) out(make(piece));
  };

  const endRuns = () => {
    endAgentRun();
    endUserRun();
  };

  const agentChunk = (content: unknown, thinking: boolean) => {
    endUserRun();
    const raw = decodeChunk(content);
    if (raw === null) {
      counted++;
      return;
    }
    const text = keep(raw);
    if (text === "") return;
    agentRun ??= { id: `acp-${period}-${++runs}`, text: [], thinking: [] };
    (thinking ? agentRun.thinking : agentRun.text).push(text);
    if (replay) return;
    out({
      kind: "textDelta",
      messageId: agentRun.id,
      text,
      ...(thinking ? { thinking: true as const } : {}),
    });
  };

  const userChunk = (content: unknown) => {
    endAgentRun();
    const raw = decodeChunk(content);
    if (raw === null) {
      counted++;
      return;
    }
    const text = keep(raw);
    if (text === "") return;
    if (userRun === null) {
      runs++;
      userRun = [];
    }
    userRun.push(text);
  };

  const room = () => MAX_PERIOD_TOOL_STATE_BYTES - state;

  /** Applies new content, raw input or both, within the period's room for open calls' state. */
  const applyState = (c: Call, content: unknown, raw: unknown, hasRaw: boolean, final: boolean) => {
    const decoded = decodeToolContent(content);
    state -= c.bytes;
    if (decoded && decoded.diffs.length > 0) c.diffs = chooseDiffs(decoded.diffs, room());
    let bytes = c.diffs.bytes;
    if (decoded) {
      const text = resultText(decoded.texts);
      // A final result is sent and freed at once, so it never stays open.
      c.result = final || Buffer.byteLength(text) <= room() - bytes ? text : "";
    }
    if (!final) bytes += Buffer.byteLength(c.result);
    if (hasRaw) {
      const text = decodeRawInput(raw);
      c.raw = text !== null && Buffer.byteLength(text) <= room() - bytes ? text : null;
    }
    const diffs = c.diffs.bytes;
    fitCard(c);
    bytes -= diffs - c.diffs.bytes;
    if (c.raw !== null) bytes += Buffer.byteLength(c.raw);
    c.bytes = bytes;
    state += bytes;
  };

  const sendUpdate = (c: Call, s: Shape) =>
    out({ kind: "toolUpdate", toolUseId: c.id, name: s.name, input: s.input });

  const free = (c: Call) => {
    state -= c.bytes;
    calls.delete(c.id);
  };

  const finish = (c: Call) => {
    const s = shapeOf(c);
    if (!same(s, c.sent)) sendUpdate(c, s);
    out({ kind: "toolResult", toolUseId: c.id, text: c.result, isError: c.status === "failed" });
    free(c);
  };
  const isFinal = (status: unknown) => status === "completed" || status === "failed";

  const toolCall = (u: Record<string, unknown>) => {
    endRuns();
    const id = decodeToolId(u.toolCallId);
    if (id === null) {
      counted++;
      return;
    }
    if (calls.has(id)) return toolUpdate(u);
    if (callCount >= MAX_PERIOD_TOOL_CALLS) {
      counted++;
      if (tooManySent) return;
      tooManySent = true;
      return out({ kind: "notice", text: TEXT.tooManyToolCalls });
    }
    callCount++;
    const c: Call = {
      ...blank(id),
      title: decodeTitle(u.title) ?? "",
      kind: decodeKind(u.kind),
      location: decodeFirstLocation(u.locations) ?? null,
      status: statusOf(u.status),
    };
    applyState(c, u.content, u.rawInput, "rawInput" in u, isFinal(u.status));
    calls.set(id, c);
    c.sent = shapeOf(c);
    out(cardEvent(id, c.sent));
    if (isFinal(c.status)) finish(c);
  };

  const toolUpdate = (u: Record<string, unknown>) => {
    endRuns();
    const id = decodeToolId(u.toolCallId);
    const c = id === null ? undefined : calls.get(id);
    if (!c) {
      counted++;
      return;
    }
    const title = decodeTitle(u.title);
    if (title !== null) c.title = title;
    if (typeof u.kind === "string") c.kind = decodeKind(u.kind);
    const location = decodeFirstLocation(u.locations);
    if (location !== undefined) c.location = location;
    const status = statusOf(u.status);
    if (status !== undefined) c.status = status;
    const final = isFinal(c.status);
    applyState(c, u.content, u.rawInput, "rawInput" in u, final);
    const s = shapeOf(c);
    if (!same(s, c.sent) && c.updates < MAX_TOOL_UPDATES_PER_CALL) {
      c.updates++;
      c.sent = s;
      sendUpdate(c, s);
    }
    if (final) finish(c);
  };

  const shapeFor = (u: unknown): Shape => {
    const tc = isObject(u) ? u : {};
    const id = decodeToolId(tc.toolCallId);
    const known = id === null ? undefined : calls.get(id);
    const c: Call = known ? { ...known } : blank(id ?? "");
    const title = decodeTitle(tc.title);
    if (title !== null) c.title = title;
    if (typeof tc.kind === "string") c.kind = decodeKind(tc.kind);
    const location = decodeFirstLocation(tc.locations);
    if (location !== undefined) c.location = location;
    const decoded = decodeToolContent(tc.content);
    if (decoded && decoded.diffs.length > 0)
      c.diffs = chooseDiffs(decoded.diffs, MAX_CALL_DIFF_BYTES);
    if ("rawInput" in tc) c.raw = decodeRawInput(tc.rawInput);
    fitCard(c);
    return shapeOf(c);
  };

  const other = (kind: string) => {
    if (kinds.has(kind) || kinds.size >= MAX_PERIOD_EVENTS) {
      counted++;
      return;
    }
    kinds.add(kind);
    out({ kind: "other", type: kind });
  };

  const update = (u: Record<string, unknown>) => {
    const kind = typeof u.sessionUpdate === "string" ? u.sessionUpdate : "";
    switch (kind) {
      case "agent_message_chunk":
        return agentChunk(u.content, false);
      case "agent_thought_chunk":
        return agentChunk(u.content, true);
      case "user_message_chunk":
        return userChunk(u.content);
      case "tool_call":
        return toolCall(u);
      case "tool_call_update":
        return toolUpdate(u);
      case "plan": {
        const entries = decodePlan(u.entries);
        if (entries === null) counted++;
        else out({ kind: "plan", entries });
        return;
      }
      case "plan_removed":
        return out({ kind: "plan", entries: [] });
      case "available_commands_update": {
        const commands = decodeCommands(u.availableCommands);
        if (commands === null) counted++;
        else out({ kind: "commands", commands });
        return;
      }
      case "usage_update": {
        const usage = decodeUsage(u);
        if (usage === null) {
          counted++;
          return;
        }
        if (usage.costUsd !== undefined) cost = usage.costUsd;
        return out({ kind: "contextUsage", usedTokens: usage.used, windowTokens: usage.size });
      }
      case "notice": {
        const text = decodeNotice(u);
        if (text === null) counted++;
        else out({ kind: "notice", text });
        return;
      }
      case "current_mode_update": {
        const mode = decodeModeId(u.currentModeId);
        if (mode === null) counted++;
        else out({ kind: "modeChanged", mode });
        return;
      }
      default:
        return other(cut(clean(kind), MAX_INFO_CHARS));
    }
  };

  return {
    update(u) {
      if (isObject(u)) update(u);
      else counted++;
    },
    endPeriod() {
      endRuns();
      for (const c of calls.values()) {
        const s = shapeOf(c);
        if (!same(s, c.sent)) sendUpdate(c, s);
      }
      calls.clear();
      state = 0;
    },
    startPeriod(isReplay) {
      period++;
      runs = 0;
      replay = isReplay;
      textBytes = 0;
      replyCut = tooManySent = false;
      callCount = 0;
      counted = 0;
      cost = undefined;
      kinds.clear();
    },
    counted: () => counted,
    cost: () => cost,
    shapeFor,
  };
}
