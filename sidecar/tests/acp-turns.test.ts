import { EventEmitter } from "node:events";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PassThrough, Writable } from "node:stream";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createAcpBackend } from "../src/acp/backend.js";
import { runningProcesses, setProcessReporter } from "../src/acp/processes.js";
import {
  EVENT_CLASS,
  MAX_CALL_DIFF_BYTES,
  MAX_CHUNK_CHARS,
  MAX_COMMAND_DESCRIPTION_CHARS,
  MAX_COMMAND_HINT_CHARS,
  MAX_COMMAND_NAME_CHARS,
  MAX_COMMANDS,
  MAX_DIFF_BYTES,
  MAX_EVENT_BYTES,
  MAX_HELD_PROMPT_BYTES,
  MAX_HELD_PROMPTS,
  MAX_INFO_CHARS,
  MAX_LOCATIONS,
  MAX_NOTICE_CHARS,
  MAX_PATH_CHARS,
  MAX_PERIOD_EVENT_BYTES,
  MAX_PERIOD_EVENTS,
  MAX_PERIOD_TEXT_BYTES,
  MAX_PERIOD_TOOL_CALLS,
  MAX_PERIOD_TOOL_STATE_BYTES,
  MAX_PLAN_ENTRIES,
  MAX_PLAN_ENTRY_CHARS,
  MAX_RAW_INPUT_CHARS,
  MAX_RESULT_CHARS,
  MAX_TITLE_CHARS,
  MAX_TOOL_CONTENT_ITEMS,
  MAX_TOOL_ID_CHARS,
  MAX_TOOL_UPDATES_PER_CALL,
  TEXT,
} from "../src/acp/types.js";
import type { AgentSession } from "../src/backend.js";
import type { StartParams } from "../src/protocol.js";

// biome-ignore lint/suspicious/noExplicitAny: events and logged messages are read loosely
type Loose = any;

const FAKE_AGENT = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));
const MIB = 1_048_576;

let dir = "";
let count = 0;
const sessions: AgentSession[] = [];
const reports: { pid: number; startMs: number; running: boolean }[] = [];

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "peroun-acp-turns-"));
  reports.length = 0;
  setProcessReporter((r) => reports.push(r));
});

afterEach(async () => {
  vi.restoreAllMocks();
  await Promise.all(sessions.splice(0).map((s) => s.close({ quitting: true }).catch(() => {})));
  await vi.waitFor(() => expect(runningProcesses()).toBe(0), { timeout: 10_000, interval: 50 });
  setProcessReporter(null);
  rmSync(dir, { recursive: true, force: true });
});

type Run = { events: Loose[]; session: AgentSession; received: () => Loose[] };

const readLog = (path: string): Loose[] =>
  existsSync(path)
    ? readFileSync(path, "utf8")
        .split("\n")
        .filter((line) => line.trim() !== "")
        .map((line) => JSON.parse(line))
        .filter((entry) => "received" in entry)
        .map((entry) => entry.received)
    : [];

type Open = {
  resumeId?: string;
  deps?: Loose;
  onEvent?: (e: Loose, events: Loose[]) => void;
};

const start = async (agent: Loose, opts: Open = {}): Promise<Omit<Run, "received">> => {
  count += 1;
  const params = {
    sessionKey: `fake-key-${count}`,
    cwd: dir,
    agent,
    ...(opts.resumeId === undefined ? {} : { resumeId: opts.resumeId }),
  } as unknown as StartParams;
  const events: Loose[] = [];
  const session = await createAcpBackend(opts.deps ?? {}).start(params, (e) => {
    events.push(e);
    opts.onEvent?.(e, events);
  });
  sessions.push(session);
  return { events, session };
};

const open = async (scenario: Loose = {}, opts: Open = {}): Promise<Run> => {
  const logPath = join(dir, `agent-${count + 1}.log`);
  const path = join(dir, `scenario-${count + 1}.json`);
  writeFileSync(path, JSON.stringify({ log: logPath, ...scenario }));
  const agent = { program: process.execPath, args: [FAKE_AGENT, path], name: "fake-agent" };
  const run = await start(agent, opts);
  return { ...run, received: () => readLog(logPath) };
};

const kinds = (events: Loose[]) => events.map((e) => e.kind);
const ofKind = (events: Loose[], kind: string) => events.filter((e) => e.kind === kind);
const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));
const bytes = (value: unknown) => Buffer.byteLength(JSON.stringify(value));
const prompts = (run: Run) => run.received().filter((m) => m.method === "session/prompt");

const until = (check: () => void, timeout = 10_000) => vi.waitFor(check, { timeout, interval: 20 });
const untilKind = (run: { events: Loose[] }, kind: string, n = 1, timeout = 10_000) =>
  until(() => expect(ofKind(run.events, kind).length).toBeGreaterThanOrEqual(n), timeout);

const ready = (run: { events: Loose[] }, timeout = 10_000) => untilKind(run, "ready", 1, timeout);

// Sends one prompt once the session is ready; returns the events from the prompt to its end.
const turn = async (
  run: { events: Loose[]; session: AgentSession },
  text = "Fake go",
  timeout = 30_000,
) => {
  await ready(run);
  const from = run.events.length;
  const ends = ofKind(run.events, "turnEnd").length;
  await run.session.prompt(text);
  await untilKind(run, "turnEnd", ends + 1, timeout);
  await sleep(50);
  return run.events.slice(from);
};

const text = (t: string) => ({
  sessionUpdate: "agent_message_chunk",
  content: { type: "text", text: t },
});
const thought = (t: string) => ({
  sessionUpdate: "agent_thought_chunk",
  content: { type: "text", text: t },
});
const userText = (t: string) => ({
  sessionUpdate: "user_message_chunk",
  content: { type: "text", text: t },
});
const call = (id: string, kind: string | undefined, title: string, extra: Loose = {}) => ({
  sessionUpdate: "tool_call",
  toolCallId: id,
  title,
  ...(kind === undefined ? {} : { kind }),
  status: "pending",
  ...extra,
});
const diff = (path: string, oldText: string | null | undefined, newText: string) =>
  oldText === undefined
    ? { type: "diff", path, newText }
    : { type: "diff", path, oldText, newText };
const result = (t: string) => ({ type: "content", content: { type: "text", text: t } });
const finish = (id: string, t: string, status = "completed") => ({
  sessionUpdate: "tool_call_update",
  toolCallId: id,
  status,
  content: [result(t)],
});

const toolUses = (events: Loose[]) =>
  events.flatMap((e) =>
    e.kind === "assistantMessage" ? e.blocks.filter((b: Loose) => b.type === "toolUse") : [],
  );
const textMessages = (events: Loose[]) =>
  events.filter(
    (e) => e.kind === "assistantMessage" && !e.blocks.some((b: Loose) => b.type === "toolUse"),
  );
const blockText = (e: Loose, type = "text") =>
  e.blocks
    .filter((b: Loose) => b.type === type)
    .map((b: Loose) => b.text)
    .join("");
const notices = (events: Loose[], line: string) =>
  events.filter((e) => e.kind === "notice" && e.text === line);
const bulk = (events: Loose[]) =>
  events.filter(
    (e) =>
      !(EVENT_CLASS.control as readonly string[]).includes(e.kind) &&
      !(EVENT_CLASS.state as readonly string[]).includes(e.kind) &&
      !(e.kind === "notice" && [TEXT.overBudget, TEXT.eventTooLarge].includes(e.text)),
  );
const lastTurnEnd = (events: Loose[]) => ofKind(events, "turnEnd").at(-1);

// An agent that runs inside the test, reached through `deps.spawn`, for replays and turns whose
// size no scenario file could hold. It answers as fake-agent.mjs does by default.
type Inside = {
  update: (u: Loose) => Promise<void>;
  exit: (code: number) => void;
  received: Loose[];
};
type Script = {
  initialize?: Loose;
  session?: Loose;
  history?: (agent: Inside) => Promise<void>;
  prompt?: (agent: Inside, n: number) => Promise<Loose | null>;
};
const INSIDE_INITIALIZE = {
  protocolVersion: 1,
  agentCapabilities: {
    loadSession: true,
    promptCapabilities: { image: true },
    sessionCapabilities: { list: {}, resume: {}, close: {} },
  },
  authMethods: [],
  agentInfo: { name: "inside-agent", version: "0.0.1" },
};
let insidePid = 2_000_000_000;

const inside = (script: Script) => {
  const received: Loose[] = [];
  const fakeChild = () => {
    const child: Loose = new EventEmitter();
    const stdout = new PassThrough();
    const stderr = new PassThrough();
    let exited = false;
    const exitWaiters = new Set<() => void>();
    const exit = (code: number | null, signal: string | null = null) => {
      if (exited) return;
      exited = true;
      child.exitCode = code;
      child.signalCode = signal;
      for (const done of exitWaiters) done();
      stdout.end();
      stderr.end();
      setImmediate(() => {
        child.emit("exit", code, signal);
        child.emit("close", code, signal);
      });
    };
    Object.assign(child, {
      pid: insidePid++,
      stdout,
      stderr,
      exitCode: null,
      signalCode: null,
      killed: false,
      kill: (signal: string = "SIGTERM") => {
        exit(null, signal);
        return true;
      },
      ref() {},
      unref() {},
    });
    setImmediate(() => child.emit("spawn"));
    return { child, stdout, exit, exitWaiters, isExited: () => exited };
  };

  let pending: Promise<void> = Promise.resolve();
  const spawn = (file: string) => {
    const { child, stdout, exit, exitWaiters, isExited } = fakeChild();
    if (/taskkill/i.test(String(file))) {
      setImmediate(() => exit(0));
      return child;
    }
    const write = async (message: Loose) => {
      if (isExited()) return;
      if (stdout.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`)) return;
      await new Promise<void>((done) => {
        stdout.once("drain", done);
        exitWaiters.add(done);
      });
    };
    const agent: Inside = {
      update: (u) => write({ method: "session/update", params: { sessionId: "s-1", update: u } }),
      exit: (code) => exit(code),
      received,
    };
    const answer = (id: unknown, result: Loose) => write({ id, result });
    const handle = async (m: Loose) => {
      received.push(m);
      if (m.method === undefined || m.id === undefined) return;
      if (m.method === "initialize") await answer(m.id, script.initialize ?? INSIDE_INITIALIZE);
      else if (m.method === "session/new")
        await answer(m.id, script.session ?? { sessionId: "s-1" });
      else if (m.method === "session/load") {
        await script.history?.(agent);
        await answer(m.id, {});
      } else if (m.method === "session/prompt") {
        const n = received.filter((r) => r.method === "session/prompt").length;
        void (async () => {
          const stop = script.prompt ? await script.prompt(agent, n) : { stopReason: "end_turn" };
          if (stop) await answer(m.id, stop);
        })();
      } else if (m.method === "session/close") await answer(m.id, {});
      else await write({ id: m.id, error: { code: -32601, message: "Method not found" } });
    };
    let partial = "";
    const stdin = new Writable({
      write(chunk, _encoding, done) {
        partial += chunk.toString("utf8");
        for (let end = partial.indexOf("\n"); end >= 0; end = partial.indexOf("\n")) {
          const line = partial.slice(0, end);
          partial = partial.slice(end + 1);
          if (line.trim() !== "") pending = pending.then(() => handle(JSON.parse(line)));
        }
        done();
      },
      final(done) {
        done();
        exit(0);
      },
    });
    stdin.on("close", () => exit(0));
    child.stdin = stdin;
    return child;
  };
  return { spawn, received };
};

describe("the turn mapper", () => {
  it("text_and_thoughts_stream_and_end_in_a_message", async () => {
    const run = await open({
      turn: [
        { update: thought("Thinking.") },
        { update: text("Hello ") },
        { delayMs: 20 },
        { update: text("from the fake agent.") },
      ],
    });
    const events = await turn(run);
    const deltas = ofKind(events, "textDelta");
    expect(deltas.length).toBeGreaterThan(0);
    const id = deltas[0].messageId;
    expect(id).toMatch(/^acp-\d+-\d+$/);
    for (const d of deltas) expect(d.messageId).toBe(id);
    const plain = deltas.filter((d) => d.thinking !== true);
    const thinking = deltas.filter((d) => d.thinking === true);
    expect(plain.map((d) => d.text).join("")).toBe("Hello from the fake agent.");
    expect(thinking.map((d) => d.text).join("")).toBe("Thinking.");
    const messages = textMessages(events);
    expect(messages).toHaveLength(1);
    expect(messages[0].messageId).toBe(id);
    expect(blockText(messages[0])).toBe("Hello from the fake agent.");
    expect(blockText(messages[0], "thinking")).toBe("Thinking.");
    const at = events.indexOf(messages[0]);
    expect(events.indexOf(deltas.at(-1))).toBeLessThan(at);
    expect(events.indexOf(lastTurnEnd(events))).toBeGreaterThan(at);
  });

  it("tool_calls_become_tool_uses", async () => {
    const table: [string | undefined, string][] = [
      ["read", "Read"],
      ["edit", "Edit"],
      ["delete", "Delete"],
      ["move", "Move"],
      ["search", "Search"],
      ["execute", "Run"],
      ["think", "Think"],
      ["fetch", "Fetch"],
      ["switch_mode", "Mode"],
      ["other", "Tool"],
      ["fake_kind", "Tool"],
      [undefined, "Tool"],
    ];
    const steps = table.map(([kind], i) => ({
      update: call(`t-${i}`, kind, `Fake ${kind ?? "none"}`, {
        locations: [{ path: `/tmp/alpha/${i}.txt` }, { path: "/tmp/alpha/second.txt" }],
      }),
    }));
    const run = await open({
      turn: [{ update: text("Before.") }, ...steps, { update: text("After.") }],
    });
    const events = await turn(run);
    const uses = toolUses(events);
    expect(uses).toHaveLength(table.length);
    table.forEach(([kind, name], i) => {
      const known = kind !== undefined && kind !== "fake_kind";
      expect(uses[i]).toEqual({
        type: "toolUse",
        id: `t-${i}`,
        name,
        input: {
          title: `Fake ${kind ?? "none"}`,
          kind: known ? kind : "other",
          file_path: `/tmp/alpha/${i}.txt`,
          ...(kind === "execute" ? { command: "Fake execute" } : {}),
        },
      });
    });
    const callMessages = events.filter((e) => e.blocks?.some((b: Loose) => b.type === "toolUse"));
    expect(callMessages.map((e) => e.messageId)).toEqual(table.map((_, i) => `acp-tool-t-${i}`));
    const messages = textMessages(events);
    expect(messages.map((m) => blockText(m))).toEqual(["Before.", "After."]);
    expect(messages[0].messageId).not.toBe(messages[1].messageId);
    const after = ofKind(events, "textDelta").filter((d) => d.text.includes("After"));
    for (const d of after) expect(d.messageId).toBe(messages[1].messageId);
  });

  it("diffs_become_edit_write_or_multiedit", async () => {
    const a = "/tmp/alpha/a.txt";
    const run = await open({
      turn: [
        { update: call("e-1", "edit", "Fake one", { content: [diff(a, "one", "two")] }) },
        { update: call("w-1", "edit", "Fake new", { content: [diff(a, null, "fresh")] }) },
        { update: call("w-2", "edit", "Fake bare", { content: [diff(a, undefined, "bare")] }) },
        {
          update: call("m-1", "edit", "Fake three", {
            content: [diff(a, "1", "2"), diff(a, null, "3"), diff(a, "4", "5")],
          }),
        },
        { update: call("r-1", "read", "Fake read", { content: [diff(a, "old", "new")] }) },
      ],
    });
    const uses = toolUses(await turn(run));
    expect(uses.map((u) => [u.id, u.name])).toEqual([
      ["e-1", "Edit"],
      ["w-1", "Write"],
      ["w-2", "Write"],
      ["m-1", "MultiEdit"],
      ["r-1", "Edit"],
    ]);
    expect(uses[0].input).toEqual({
      title: "Fake one",
      kind: "edit",
      file_path: a,
      old_string: "one",
      new_string: "two",
    });
    expect(uses[1].input).toEqual({
      title: "Fake new",
      kind: "edit",
      file_path: a,
      content: "fresh",
    });
    expect(uses[2].input).toEqual({
      title: "Fake bare",
      kind: "edit",
      file_path: a,
      content: "bare",
    });
    expect(uses[3].input).toEqual({
      title: "Fake three",
      kind: "edit",
      file_path: a,
      edits: [
        { old_string: "1", new_string: "2" },
        { old_string: "", new_string: "3" },
        { old_string: "4", new_string: "5" },
      ],
    });
    expect(uses[4].input).toEqual({
      title: "Fake read",
      kind: "read",
      file_path: a,
      old_string: "old",
      new_string: "new",
    });
  });

  it("diffs_of_other_paths_are_named_in_the_title", async () => {
    const [a, b, c] = ["/tmp/alpha/a.txt", "/tmp/alpha/b.txt", "/tmp/alpha/c.txt"];
    const run = await open({
      turn: [
        {
          update: call("o-2", "edit", "Fake many", {
            content: [diff(a, "1", "2"), diff(b, "x", "y"), diff(a, "3", "4"), diff(c, null, "z")],
          }),
        },
        {
          update: call("o-1", "edit", "Fake two", {
            content: [diff(a, "1", "2"), diff(b, "x", "y")],
          }),
        },
        { update: call("o-0", "edit", "Fake one", { content: [diff(a, "1", "2")] }) },
      ],
    });
    const uses = toolUses(await turn(run));
    expect(uses[0].name).toBe("MultiEdit");
    expect(uses[0].input).toEqual({
      title: "Fake many (and 2 other files)",
      kind: "edit",
      file_path: a,
      edits: [
        { old_string: "1", new_string: "2" },
        { old_string: "3", new_string: "4" },
      ],
      note: "and 2 other files",
    });
    expect(uses[1].name).toBe("Edit");
    expect(uses[1].input.title).toBe(`Fake two${TEXT.otherFiles(1)}`);
    expect(uses[1].input.title.endsWith(" (and 1 other file)")).toBe(true);
    expect(uses[1].input.note).toBe("and 1 other file");
    expect(uses[1].input.file_path).toBe(a);
    expect(uses[2].input.title).toBe("Fake one");
    expect(uses[2].input.note).toBeUndefined();
  });

  it("too_large_diffs_show_their_path", async () => {
    const big = "/tmp/alpha/big.txt";
    const twoByte = `${"é".repeat(MAX_DIFF_BYTES / 2)}a`;
    expect(Buffer.byteLength(twoByte)).toBe(MAX_DIFF_BYTES + 1);
    const third = "t".repeat(MAX_CALL_DIFF_BYTES / 2);
    const run = await open({
      turn: [
        { update: call("big-1", "edit", "Fake big", { content: [diff(big, "x", twoByte)] }) },
        {
          update: call("big-3", "edit", "Fake thirds", {
            content: [diff(big, null, third), diff(big, null, third), diff(big, null, third)],
          }),
        },
      ],
    });
    const uses = toolUses(await turn(run));
    expect(uses[0]).toEqual({
      type: "toolUse",
      id: "big-1",
      name: "Edit",
      input: {
        title: `Fake big${TEXT.diffTooLarge}`,
        kind: "edit",
        file_path: big,
        note: "diff too large to show",
      },
    });
    expect(uses[0].input.title.endsWith(" (diff too large to show)")).toBe(true);
    expect(uses[1].name).toBe("MultiEdit");
    expect(uses[1].input.edits).toEqual([
      { old_string: "", new_string: third },
      { old_string: "", new_string: third },
    ]);
    expect(uses[1].input.title).toBe(`Fake thirds${TEXT.diffTooLarge}`);
    expect(uses[1].input.note).toBe("diff too large to show");
  }, 30_000);

  it("tool_updates_and_results", async () => {
    const run = await open({
      turn: [
        { update: call("t-u", "edit", "Fake one") },
        { update: { sessionUpdate: "tool_call_update", toolCallId: "t-u", title: "Fake two" } },
        { update: finish("t-u", "done") },
        { update: finish("t-u", "done again") },
        { update: call("t-f", "execute", "Fake run") },
        { update: finish("t-f", "boom", "failed") },
      ],
    });
    const events = await turn(run);
    const updates = ofKind(events, "toolUpdate");
    expect(updates.filter((u) => u.toolUseId === "t-u")).toEqual([
      {
        kind: "toolUpdate",
        toolUseId: "t-u",
        name: "Edit",
        input: { title: "Fake two", kind: "edit" },
      },
    ]);
    const results = ofKind(events, "toolResult");
    expect(results).toEqual([
      { kind: "toolResult", toolUseId: "t-u", text: "done", isError: false },
      { kind: "toolResult", toolUseId: "t-f", text: "boom", isError: true },
    ]);
    expect(lastTurnEnd(events).text).toBe(TEXT.notShown(1).trim());
  });
});

describe("other updates and the turn's end", () => {
  const plan = (entries: Loose[]) => ({ sessionUpdate: "plan", entries });

  it("plans_replace_the_last", async () => {
    const run = await open({
      turn: [
        {
          update: plan([
            { content: "Fake first", priority: "high", status: "pending" },
            { content: "Fake second", priority: "medium", status: "in_progress" },
            { content: "Fake third", priority: "low", status: "completed" },
          ]),
        },
        { update: plan([{ content: "Fake only", priority: "low", status: "in_progress" }]) },
        { update: { sessionUpdate: "plan_removed" } },
      ],
    });
    const plans = ofKind(await turn(run), "plan");
    expect(plans).toEqual([
      {
        kind: "plan",
        entries: [
          { content: "Fake first", priority: "high", status: "pending" },
          { content: "Fake second", priority: "medium", status: "inProgress" },
          { content: "Fake third", priority: "low", status: "completed" },
        ],
      },
      { kind: "plan", entries: [{ content: "Fake only", priority: "low", status: "inProgress" }] },
      { kind: "plan", entries: [] },
    ]);
  });

  it("usage_and_cost", async () => {
    const usage = (used: number, size: number | undefined, cost?: Loose) => ({
      sessionUpdate: "usage_update",
      used,
      ...(size === undefined ? {} : { size }),
      ...(cost === undefined ? {} : { cost }),
    });
    const dollars = await open({
      turn: [
        { update: usage(10, 100, { amount: 0.25, currency: "USD" }) },
        { update: usage(20, undefined) },
      ],
    });
    const events = await turn(dollars);
    expect(ofKind(events, "contextUsage")).toEqual([
      { kind: "contextUsage", usedTokens: 10, windowTokens: 100 },
      { kind: "contextUsage", usedTokens: 20, windowTokens: null },
    ]);
    expect(lastTurnEnd(events).costUsd).toBe(0.25);

    const euros = await open({
      turn: [{ update: usage(5, 50, { amount: 3, currency: "EUR" }) }],
    });
    const other = await turn(euros);
    expect(ofKind(other, "contextUsage")).toHaveLength(1);
    expect(lastTurnEnd(other).costUsd).toBeUndefined();
  });

  it("stop_reasons_end_the_turn", async () => {
    const cases: [string, boolean, string | undefined][] = [
      ["end_turn", false, undefined],
      ["cancelled", false, undefined],
      ["other", false, undefined],
      ["refusal", true, TEXT.refused],
      ["max_tokens", true, TEXT.tokenLimit],
      ["max_turn_requests", true, TEXT.turnLimit],
    ];
    const runs = await Promise.all(cases.map(([stopReason]) => open({ stopReason })));
    const ends = await Promise.all(runs.map(async (run) => lastTurnEnd(await turn(run))));
    cases.forEach(([, isError, line], i) => {
      expect(ends[i].isError).toBe(isError);
      expect(ends[i].text).toBe(line);
      expect(typeof ends[i].durationMs).toBe("number");
    });
  });

  it("unknown_updates_are_counted", async () => {
    const unknown = { update: { sessionUpdate: "fake_unknown_kind" } };
    const run = await open({ turn: [unknown, unknown, unknown] });
    const events = await turn(run);
    const others = ofKind(events, "other");
    expect(others).toHaveLength(1);
    expect(String(others[0].type)).toContain("fake_unknown_kind");
    expect(lastTurnEnd(events).text).toBe(TEXT.notShown(2).trim());
  });
});

describe("budgets", () => {
  it("reply_text_is_capped_per_period", async () => {
    const four = "\u{1D7D8}".repeat(1_024);
    expect(Buffer.byteLength(four)).toBe(4_096);
    const chunks = MAX_PERIOD_TEXT_BYTES / 4_096 + 100;
    const run = await open({ flood: { count: chunks, update: text(four), when: "prompt" } });
    const events = await turn(run, "Fake go", 60_000);
    const kept = textMessages(events)
      .map((m) => blockText(m))
      .join("");
    expect(Buffer.byteLength(kept)).toBeLessThanOrEqual(MAX_PERIOD_TEXT_BYTES);
    expect(Buffer.byteLength(kept)).toBeGreaterThan(MAX_PERIOD_TEXT_BYTES - 4_096);
    expect(kept).toMatch(/^(?:\u{1D7D8})+$/u);
    const streamed = ofKind(events, "textDelta")
      .map((d) => d.text)
      .join("");
    expect(Buffer.byteLength(streamed)).toBeLessThanOrEqual(MAX_PERIOD_TEXT_BYTES);
    expect(notices(events, TEXT.replyTooLong)).toHaveLength(1);

    const quotes = '"'.repeat(4_096);
    const opening = await open({
      flood: { count: chunks, update: userText(quotes), when: "start" },
    });
    await ready(opening, 60_000);
    await sleep(100);
    const users = ofKind(opening.events, "userMessage");
    expect(users.length).toBeGreaterThan(1);
    for (const u of users) expect(bytes(u)).toBeLessThanOrEqual(MAX_EVENT_BYTES);
    const joined = users.map((u) => u.text).join("");
    expect(joined).toBe('"'.repeat(joined.length));
    expect(Buffer.byteLength(joined)).toBeLessThanOrEqual(MAX_PERIOD_TEXT_BYTES);
    expect(Buffer.byteLength(joined)).toBeGreaterThan(MAX_PERIOD_TEXT_BYTES - 4_096);
    expect(notices(opening.events, TEXT.replyTooLong)).toHaveLength(1);
  }, 120_000);

  it("no_event_passes_the_byte_limit", async () => {
    const quotes = '"'.repeat(MAX_CHUNK_CHARS);
    const flood = { count: MAX_PERIOD_TEXT_BYTES / MAX_CHUNK_CHARS, update: text(quotes) };
    const run = await open({ flood: { ...flood, when: "prompt" } });
    const events = await turn(run, "Fake go", 60_000);
    for (const e of run.events) expect(bytes(e)).toBeLessThanOrEqual(MAX_EVENT_BYTES);
    const messages = textMessages(events);
    expect(messages.length).toBeGreaterThan(1);
    expect(messages.map((m) => blockText(m)).join("")).toBe('"'.repeat(MAX_PERIOD_TEXT_BYTES));
    messages.slice(1).forEach((m, i) => {
      expect(m.messageId).toBe(`${messages[0].messageId}-${i + 2}`);
    });

    const entries = Array.from({ length: MAX_PLAN_ENTRIES }, () => ({
      content: '"'.repeat(MAX_PLAN_ENTRY_CHARS),
      priority: "high",
      status: "pending",
    }));
    const planned = await open({ turn: [{ update: { sessionUpdate: "plan", entries } }] });
    const plans = ofKind(await turn(planned), "plan");
    expect(plans).toHaveLength(1);
    expect(plans[0].entries).toHaveLength(MAX_PLAN_ENTRIES);
    expect(plans[0].entries[0].content).toBe('"'.repeat(MAX_PLAN_ENTRY_CHARS));
    expect(bytes(plans[0])).toBeLessThanOrEqual(MAX_EVENT_BYTES);

    const notice = (title: string) => ({ sessionUpdate: "notice", title, severity: "info" });
    const forced = await open({
      turn: [
        { update: notice("fake-oversized one") },
        { update: notice("fake-oversized two") },
        { update: text("Fine.") },
      ],
    });
    await ready(forced);
    const real = Buffer.byteLength.bind(Buffer);
    vi.spyOn(Buffer, "byteLength").mockImplementation(((value: Loose, encoding?: Loose) =>
      typeof value === "string" && value.includes("fake-oversized")
        ? MAX_EVENT_BYTES + 1
        : real(value, encoding)) as Loose);
    const after = await turn(forced);
    vi.restoreAllMocks();
    expect(JSON.stringify(after)).not.toContain("fake-oversized");
    expect(notices(after, TEXT.eventTooLarge)).toHaveLength(1);
    expect(textMessages(after).map((m) => blockText(m))).toEqual(["Fine."]);
    expect(lastTurnEnd(after).text).toBe(TEXT.notShown(2).trim());
  }, 120_000);

  const HALF = MAX_CALL_DIFF_BYTES / 2;
  const OLD = "o".repeat(HALF);
  const NEW = "n".repeat(HALF);
  const bigCall = (id: string) =>
    call(id, "edit", `Fake big ${id}`, { content: [diff("/tmp/alpha/big.txt", OLD, NEW)] });
  const planUpdate = {
    sessionUpdate: "plan",
    entries: [{ content: "Fake step", priority: "low", status: "pending" }],
  };
  const insideAgent = { program: process.execPath, args: ["inside-agent"], name: "inside-agent" };
  const total = (events: Loose[]) => events.reduce((sum, e) => sum + bytes(e), 0);

  it("period_budgets_count_what_they_hold_back", async () => {
    const calls = 30;
    const { spawn } = inside({
      prompt: async (agent) => {
        for (let i = 0; i < calls; i++) {
          await agent.update(bigCall(`b-${i}`));
          await agent.update(finish(`b-${i}`, "ok"));
        }
        return { stopReason: "end_turn" };
      },
    });
    const heavy = await start(insideAgent, { deps: { spawn } });
    const events = await turn(heavy, "Fake go", 120_000);
    expect(total(events)).toBeGreaterThan(MAX_PERIOD_EVENT_BYTES);
    const uses = toolUses(events);
    const results = ofKind(events, "toolResult");
    expect(ofKind(events, "toolUpdate")).toEqual([]);
    expect(uses.length).toBeGreaterThan(0);
    expect(uses.length).toBeLessThan(calls);
    expect(results.length).toBeLessThan(calls);
    const sentIds = uses.map((u) => u.id);
    for (const r of results) expect(sentIds).toContain(r.toolUseId);
    const over = notices(events, TEXT.overBudget);
    expect(over).toHaveLength(1);
    const overAt = events.indexOf(over[0]);
    for (const e of bulk(events)) expect(events.indexOf(e)).toBeLessThan(overAt);
    const hidden = 2 * calls - uses.length - results.length;
    expect(hidden).toBeGreaterThan(0);
    expect(lastTurnEnd(events).text).toBe(TEXT.notShown(hidden).trim());

    const coalesced = async (update: Loose, kind: string) => {
      const run = await open({
        flood: { count: MAX_PERIOD_EVENTS + 1, update, when: "prompt" },
        turn: [{ update: text("Fake after") }, { delayMs: 300 }],
      });
      const got = await turn(run, "Fake go", 60_000);
      const states = ofKind(got, kind);
      expect(states).toHaveLength(MAX_PERIOD_EVENTS + 1);
      const at = got.flatMap((e, i) => (e.kind === kind ? [i] : []));
      const deltaAt = got.findIndex((e) => e.kind === "textDelta");
      expect(deltaAt).toBeGreaterThan(-1);
      expect(at[MAX_PERIOD_EVENTS - 1]).toBeLessThan(deltaAt);
      expect(at[MAX_PERIOD_EVENTS]).toBeGreaterThan(deltaAt);
      expect(notices(got, TEXT.overBudget)).toEqual([]);
      return states;
    };
    const plans = await coalesced(planUpdate, "plan");
    expect(plans.at(-1)).toEqual({ kind: "plan", entries: planUpdate.entries });
    const modes = await coalesced(
      { sessionUpdate: "current_mode_update", currentModeId: "fake-mode" },
      "modeChanged",
    );
    expect(modes.at(-1)).toEqual({ kind: "modeChanged", mode: "fake-mode" });

    const opening = await open({
      flood: { count: MAX_PERIOD_EVENTS + 1, update: planUpdate, when: "start" },
    });
    await ready(opening, 60_000);
    await sleep(200);
    const readyAt = opening.events.findIndex((e) => e.kind === "ready");
    expect(ofKind(opening.events.slice(0, readyAt), "plan")).toHaveLength(MAX_PERIOD_EVENTS);
    expect(opening.events[readyAt + 1]?.kind).toBe("plan");
    expect(ofKind(opening.events, "plan")).toHaveLength(MAX_PERIOD_EVENTS + 1);
  }, 240_000);

  it("control_events_pass_every_budget", async () => {
    let flooded = 0;
    let release: () => void = () => {};
    const pastBoth = async (agent: Inside, tag: string) => {
      for (let i = 0; i < 25; i++) {
        await agent.update(bigCall(`${tag}-${i}`));
        await agent.update(finish(`${tag}-${i}`, "ok"));
      }
      for (let i = 0; i <= MAX_PERIOD_EVENTS; i++) await agent.update(planUpdate);
    };
    const { spawn, received } = inside({
      initialize: {
        ...INSIDE_INITIALIZE,
        agentCapabilities: { loadSession: true, promptCapabilities: { image: false } },
      },
      history: async (agent) => {
        for (let i = 0; i < 200; i++) {
          await agent.update(bigCall(`r-${i}`));
          await agent.update(finish(`r-${i}`, "ok"));
        }
        await agent.update(planUpdate);
      },
      prompt: async (agent, n) => {
        await pastBoth(agent, `p${n}`);
        flooded = n;
        if (n === 1) {
          await new Promise<void>((done) => {
            release = done;
          });
          return { stopReason: "end_turn" };
        }
        agent.exit(3);
        return null;
      },
    });
    const run = await start(insideAgent, { deps: { spawn }, resumeId: "alpha-old" });
    await ready(run, 180_000);
    await sleep(200);
    const readyAt = run.events.findIndex((e) => e.kind === "ready");
    expect(total(run.events.slice(0, readyAt))).toBeGreaterThan(MAX_PERIOD_EVENT_BYTES);
    expect(notices(run.events.slice(0, readyAt), TEXT.overBudget)).toHaveLength(1);
    expect(run.events[readyAt + 1]).toEqual({ kind: "plan", entries: planUpdate.entries });

    const turnFrom = run.events.length;
    await run.session.prompt("Fake go");
    await until(() => expect(flooded).toBe(1), 120_000);
    await sleep(500);
    await run.session
      .prompt("Fake look", { images: [{ mediaType: "image/png", data: "ZmFrZQ==" }] })
      .catch(() => {});
    await untilKind(run, "promptBlocked");
    expect(ofKind(run.events, "promptBlocked")).toEqual([
      { kind: "promptBlocked", reason: TEXT.noImages },
    ]);
    release();
    await untilKind(run, "turnEnd", 1, 30_000);
    const first = run.events.slice(turnFrom);
    expect(notices(first, TEXT.overBudget)).toHaveLength(1);
    expect(lastTurnEnd(first).isError).toBe(false);
    const sent = received.filter((m) => m.method === "session/prompt");
    expect(sent).toHaveLength(1);

    const crashFrom = run.events.length;
    await run.session.prompt("Fake again");
    await untilKind(run, "closed", 1, 120_000);
    const crash = run.events.slice(crashFrom);
    expect(flooded).toBe(2);
    const ending = crash.filter((e) => ["turnEnd", "error", "closed"].includes(e.kind));
    expect(kinds(ending)).toEqual(["turnEnd", "error", "closed"]);
    expect(ending[0].isError).toBe(true);
    expect(ending[1].message).toBe(TEXT.exited(3));
  }, 300_000);

  it("tool_state_is_bounded_and_freed", async () => {
    const two = "w".repeat(2 * MIB);
    expect(16 * Buffer.byteLength(two)).toBe(MAX_PERIOD_TOOL_STATE_BYTES);
    const write = (id: string, raw = false) =>
      call(id, "edit", `Fake state ${id}`, {
        content: [diff(`/tmp/alpha/${id}.txt`, null, two)],
        ...(raw ? { rawInput: { fake: id } } : {}),
      });
    const { spawn } = inside({
      prompt: async (agent, n) => {
        if (n === 1) {
          for (let i = 1; i <= 20; i++) await agent.update(write(`s-${i}`, i > 16));
          await agent.update(finish("s-1", "ok"));
          await agent.update(write("s-21"));
        } else await agent.update(write("s-next"));
        return { stopReason: "end_turn" };
      },
    });
    const run = await start(insideAgent, { deps: { spawn } });
    const events = await turn(run, "Fake go", 60_000);
    const uses = toolUses(events);
    expect(uses.map((u) => u.id)).toEqual([
      ...Array.from({ length: 20 }, (_, i) => `s-${i + 1}`),
      "s-21",
    ]);
    for (const u of uses.slice(0, 16)) {
      expect(u.name).toBe("Write");
      expect(u.input.content.length).toBe(two.length);
    }
    for (const u of uses.slice(16, 20)) {
      expect(u.name).toBe("Edit");
      expect(u.input.title).toBe(`Fake state ${u.id}${TEXT.diffTooLarge}`);
      expect(u.input.file_path).toBe(`/tmp/alpha/${u.id}.txt`);
      expect(u.input.content).toBeUndefined();
      expect(u.input.raw_input).toBeUndefined();
    }
    const resultAt = events.findIndex((e) => e.kind === "toolResult" && e.toolUseId === "s-1");
    const lastAt = events.findIndex((e) => e.messageId === "acp-tool-s-21");
    expect(resultAt).toBeGreaterThan(-1);
    expect(resultAt).toBeLessThan(lastAt);
    expect(uses[20].name).toBe("Write");
    expect(uses[20].input.content.length).toBe(two.length);

    const next = toolUses(await turn(run, "Fake again", 60_000));
    expect(next).toHaveLength(1);
    expect(next[0].name).toBe("Write");
    expect(next[0].input.content.length).toBe(two.length);
  }, 120_000);

  it("held_prompts_are_capped_in_bytes", async () => {
    expect(4 * 7_340_032).toBeLessThanOrEqual(MAX_HELD_PROMPT_BYTES);
    expect(5 * 7_340_032).toBeGreaterThan(MAX_HELD_PROMPT_BYTES);
    const run = await open({ delayMs: { "session/new": 3_000 } });
    const big = "h".repeat(7_340_032 - 64);
    for (let i = 0; i < 5; i++) await run.session.prompt(big).catch(() => {});
    await untilKind(run, "promptBlocked");
    expect(ofKind(run.events, "ready")).toEqual([]);
    expect(ofKind(run.events, "promptBlocked")).toEqual([
      { kind: "promptBlocked", reason: TEXT.busy },
    ]);
    await until(() => expect(prompts(run)).toHaveLength(4), 60_000);
  }, 120_000);

  it("tool_updates_are_capped_per_call", async () => {
    expect(MAX_TOOL_UPDATES_PER_CALL).toBe(100);
    const retitle = (i: number) => ({
      update: { sessionUpdate: "tool_call_update", toolCallId: "t-c", title: `Fake ${i}` },
    });
    const run = await open({
      turn: [
        { update: call("t-c", "edit", "Fake 0") },
        ...Array.from({ length: 150 }, (_, i) => retitle(i + 1)),
        { update: finish("t-c", "done") },
      ],
    });
    const events = await turn(run);
    const updates = ofKind(events, "toolUpdate").filter((u) => u.toolUseId === "t-c");
    expect(updates).toHaveLength(MAX_TOOL_UPDATES_PER_CALL + 1);
    expect(updates.slice(0, 100).map((u) => u.input.title)).toEqual(
      Array.from({ length: 100 }, (_, i) => `Fake ${i + 1}`),
    );
    expect(updates[100].input.title).toBe("Fake 150");
    const resultAt = events.findIndex((e) => e.kind === "toolResult" && e.toolUseId === "t-c");
    expect(events.indexOf(updates[100])).toBe(resultAt - 1);
  });

  it("tool_calls_are_capped_per_period", async () => {
    const calls = Array.from({ length: MAX_PERIOD_TOOL_CALLS + 1 }, (_, i) =>
      call(`c-${i}`, "read", `Fake ${i}`),
    );
    const live = await open({ turn: calls.map((update) => ({ update })) });
    const events = await turn(live, "Fake go", 60_000);
    expect(toolUses(events)).toHaveLength(MAX_PERIOD_TOOL_CALLS);
    expect(toolUses(events).at(-1).id).toBe(`c-${MAX_PERIOD_TOOL_CALLS - 1}`);
    expect(notices(events, TEXT.tooManyToolCalls)).toHaveLength(1);

    const replay = await open({ history: calls }, { resumeId: "alpha-old" });
    await ready(replay, 60_000);
    await sleep(200);
    expect(toolUses(replay.events)).toHaveLength(MAX_PERIOD_TOOL_CALLS);
    expect(notices(replay.events, TEXT.tooManyToolCalls)).toHaveLength(1);
  }, 120_000);
});

describe("prompts", () => {
  const image = { mediaType: "image/png", data: "ZmFrZS1pbWFnZQ==" };
  const noImages = {
    protocolVersion: 1,
    agentCapabilities: { promptCapabilities: { image: false } },
  };

  it("images_need_the_capability", async () => {
    const plain = await open({ initialize: noImages });
    await ready(plain);
    await plain.session.prompt("Fake look", { images: [image] } as Loose).catch(() => {});
    await untilKind(plain, "promptBlocked");
    expect(ofKind(plain.events, "promptBlocked")).toEqual([
      { kind: "promptBlocked", reason: TEXT.noImages },
    ]);
    await sleep(300);
    expect(prompts(plain)).toEqual([]);
    expect(ofKind(plain.events, "turnEnd")).toEqual([]);

    const seeing = await open();
    await ready(seeing);
    await seeing.session.prompt("Fake look", { images: [image] } as Loose);
    await untilKind(seeing, "turnEnd");
    expect(prompts(seeing)).toHaveLength(1);
    expect(prompts(seeing)[0].params).toEqual({
      sessionId: "s-1",
      prompt: [
        { type: "text", text: "Fake look" },
        { type: "image", mimeType: "image/png", data: "ZmFrZS1pbWFnZQ==" },
      ],
    });
  });

  it("mentions_stay_in_the_text", async () => {
    const run = await open();
    const message = "Compare @/tmp/alpha/one.txt with @/tmp/alpha/two.txt in @/tmp/alpha/";
    await turn(run, message);
    expect(prompts(run).map((m) => m.params.prompt)).toEqual([[{ type: "text", text: message }]]);
  });

  it("interrupt_sends_cancel_and_ends_the_turn", async () => {
    const run = await open({ turn: [{ update: text("Working") }, { delayMs: 60_000 }] });
    await ready(run);
    await run.session.prompt("Fake go");
    await until(() => expect(prompts(run)).toHaveLength(1));
    await untilKind(run, "textDelta");
    await run.session.interrupt();
    await untilKind(run, "turnEnd");
    const cancels = run.received().filter((m) => m.method === "session/cancel");
    expect(cancels).toHaveLength(1);
    expect(cancels[0].params).toEqual({ sessionId: "s-1" });
    expect(cancels[0].id).toBeUndefined();
    const end = lastTurnEnd(run.events);
    expect(end.isError).toBe(false);
    expect(end.text).toBeUndefined();
    expect(ofKind(run.events, "closed")).toEqual([]);
  });

  it("a_stuck_cancel_ends_the_turn_and_the_agent", async () => {
    const run = await open(
      { ignoreCancel: true, turn: [{ update: text("Working") }, { delayMs: 60_000 }] },
      { deps: { timeouts: { cancelGrace: 300 } } },
    );
    await ready(run);
    const pid = reports.find((r) => r.running)?.pid;
    expect(pid).toBeDefined();
    await run.session.prompt("Fake go");
    await until(() => expect(prompts(run)).toHaveLength(1));
    await run.session.interrupt();
    await untilKind(run, "closed", 1, 10_000);
    const end = lastTurnEnd(run.events);
    expect(end).toBeDefined();
    expect(end.isError).toBe(false);
    expect(notices(run.events, TEXT.didNotStop)).toHaveLength(1);
    expect(run.received().filter((m) => m.method === "session/cancel")).toHaveLength(1);
    await until(() =>
      expect(reports).toContainEqual(expect.objectContaining({ pid, running: false })),
    );
  });

  it("prompts_before_ready_are_held_in_order", async () => {
    let promptsAtFirstEnd = -1;
    let promptsAtReady = -1;
    let logged: () => Loose[] = () => [];
    const run = await open(
      { delayMs: { "session/new": 500 }, turn: [{ delayMs: 300 }] },
      {
        onEvent: (e, events) => {
          if (e.kind === "ready")
            promptsAtReady = logged().filter((m) => m.method === "session/prompt").length;
          if (e.kind === "turnEnd" && ofKind(events, "turnEnd").length === 1) {
            promptsAtFirstEnd = logged().filter((m) => m.method === "session/prompt").length;
          }
        },
      },
    );
    logged = run.received;
    await run.session.prompt("Fake first");
    await run.session.prompt("Fake second");
    expect(ofKind(run.events, "ready")).toEqual([]);
    expect(prompts(run)).toEqual([]);
    await untilKind(run, "turnEnd", 2);
    const order = run.received().map((m) => m.method);
    expect(order.indexOf("session/new")).toBeLessThan(order.indexOf("session/prompt"));
    expect(prompts(run).map((m) => m.params.prompt[0].text)).toEqual(["Fake first", "Fake second"]);
    expect(promptsAtReady).toBe(0);
    expect(promptsAtFirstEnd).toBe(1);
    expect(run.events.findIndex((e) => e.kind === "ready")).toBeLessThan(
      run.events.findIndex((e) => e.kind === "turnEnd"),
    );

    expect(MAX_HELD_PROMPTS).toBe(16);
    const crowded = await open({ delayMs: { "session/new": 3_000 } });
    for (let i = 1; i <= MAX_HELD_PROMPTS + 1; i++) {
      await crowded.session.prompt(`Fake ${i}`).catch(() => {});
    }
    await untilKind(crowded, "promptBlocked");
    expect(ofKind(crowded.events, "ready")).toEqual([]);
    expect(ofKind(crowded.events, "promptBlocked")).toEqual([
      { kind: "promptBlocked", reason: TEXT.busy },
    ]);
  });
});

describe("field_caps_hold_at_n_and_n_plus_one", () => {
  const once = async (steps: Loose[]) =>
    turn(await open({ turn: steps.map((update) => ({ update })) }));
  const repeat = (c: string, n: number) => c.repeat(n);

  it("MAX_CHUNK_CHARS", async () => {
    const events = await once([
      text(repeat("a", MAX_CHUNK_CHARS)),
      call("x", "read", "Fake split"),
      text(repeat("b", MAX_CHUNK_CHARS + 1)),
    ]);
    expect(textMessages(events).map((m) => blockText(m))).toEqual([
      repeat("a", MAX_CHUNK_CHARS),
      repeat("b", MAX_CHUNK_CHARS),
    ]);
  }, 30_000);

  it("MAX_TOOL_ID_CHARS", async () => {
    const uses = toolUses(
      await once([
        call(repeat("p", MAX_TOOL_ID_CHARS), "read", "Fake p"),
        call(repeat("q", MAX_TOOL_ID_CHARS + 1), "read", "Fake q"),
      ]),
    );
    expect(uses.map((u) => u.id)).toEqual([
      repeat("p", MAX_TOOL_ID_CHARS),
      repeat("q", MAX_TOOL_ID_CHARS),
    ]);
  });

  it("MAX_TITLE_CHARS", async () => {
    const uses = toolUses(
      await once([
        call("t-1", "read", repeat("T", MAX_TITLE_CHARS)),
        call("t-2", "read", repeat("U", MAX_TITLE_CHARS + 1)),
      ]),
    );
    expect(uses.map((u) => u.input.title)).toEqual([
      repeat("T", MAX_TITLE_CHARS),
      repeat("U", MAX_TITLE_CHARS),
    ]);
  });

  it("MAX_TOOL_CONTENT_ITEMS", async () => {
    const a = "/tmp/alpha/a.txt";
    const filler = (n: number) => Array.from({ length: n }, () => result("Fake filler"));
    const uses = toolUses(
      await once([
        call("c-1", "read", "Fake last read", {
          content: [...filler(MAX_TOOL_CONTENT_ITEMS - 1), diff(a, "1", "2")],
        }),
        call("c-2", "read", "Fake not read", {
          content: [...filler(MAX_TOOL_CONTENT_ITEMS), diff(a, "1", "2")],
        }),
      ]),
    );
    expect(uses[0].name).toBe("Edit");
    expect(uses[0].input.old_string).toBe("1");
    expect(uses[1].name).toBe("Read");
    expect(uses[1].input.old_string).toBeUndefined();
    expect(uses[1].input.file_path).toBeUndefined();
  });

  it("MAX_LOCATIONS", async () => {
    const wrong = (n: number) => Array.from({ length: n }, () => ({ path: 5 }));
    const uses = toolUses(
      await once([
        call("l-1", "read", "Fake last place", {
          locations: [...wrong(MAX_LOCATIONS - 1), { path: "/tmp/alpha/kept.txt" }],
        }),
        call("l-2", "read", "Fake no place", {
          locations: [...wrong(MAX_LOCATIONS), { path: "/tmp/alpha/unread.txt" }],
        }),
      ]),
    );
    expect(uses[0].input.file_path).toBe("/tmp/alpha/kept.txt");
    expect(uses[1].input.file_path).toBeUndefined();
  });

  it("MAX_PATH_CHARS", async () => {
    const kept = `/${repeat("p", MAX_PATH_CHARS - 1)}`;
    const long = `/${repeat("q", MAX_PATH_CHARS)}`;
    const uses = toolUses(
      await once([
        call("p-1", "read", "Fake kept", { locations: [{ path: kept }] }),
        call("p-2", "read", "Fake long", { locations: [{ path: long }] }),
      ]),
    );
    expect(uses[0].input.file_path).toBe(kept);
    expect(uses[1].input.file_path).toBe(long.slice(0, MAX_PATH_CHARS));
  });

  it("MAX_RAW_INPUT_CHARS", async () => {
    const raw = (n: number) => ({ v: repeat("x", n - 8) });
    expect(JSON.stringify(raw(MAX_RAW_INPUT_CHARS))).toHaveLength(MAX_RAW_INPUT_CHARS);
    const uses = toolUses(
      await once([
        call("r-1", "read", "Fake raw", { rawInput: raw(MAX_RAW_INPUT_CHARS) }),
        call("r-2", "read", "Fake raw long", { rawInput: raw(MAX_RAW_INPUT_CHARS + 1) }),
      ]),
    );
    expect(uses[0].input.raw_input).toBe(JSON.stringify(raw(MAX_RAW_INPUT_CHARS)));
    expect(uses[1].input.raw_input).toBeUndefined();
  });

  it("MAX_RESULT_CHARS", async () => {
    const events = await once([
      call("o-1", "read", "Fake out"),
      finish("o-1", repeat("r", MAX_RESULT_CHARS)),
      call("o-2", "read", "Fake out long"),
      finish("o-2", repeat("s", MAX_RESULT_CHARS + 1)),
    ]);
    expect(ofKind(events, "toolResult").map((r) => r.text)).toEqual([
      repeat("r", MAX_RESULT_CHARS),
      repeat("s", MAX_RESULT_CHARS),
    ]);
  });

  it("MAX_PLAN_ENTRIES and MAX_PLAN_ENTRY_CHARS", async () => {
    const entries = (n: number, content = "Fake entry") =>
      Array.from({ length: n }, () => ({ content, priority: "medium", status: "pending" }));
    const plans = ofKind(
      await once([
        { sessionUpdate: "plan", entries: entries(MAX_PLAN_ENTRIES) },
        { sessionUpdate: "plan", entries: entries(MAX_PLAN_ENTRIES + 1) },
        { sessionUpdate: "plan", entries: entries(1, repeat("k", MAX_PLAN_ENTRY_CHARS)) },
        { sessionUpdate: "plan", entries: entries(1, repeat("l", MAX_PLAN_ENTRY_CHARS + 1)) },
      ]),
      "plan",
    );
    expect(plans.map((p) => p.entries.length)).toEqual([MAX_PLAN_ENTRIES, MAX_PLAN_ENTRIES, 1, 1]);
    expect(plans[2].entries[0].content).toBe(repeat("k", MAX_PLAN_ENTRY_CHARS));
    expect(plans[3].entries[0].content).toBe(repeat("l", MAX_PLAN_ENTRY_CHARS));
  });

  it("MAX_COMMANDS and the command field caps", async () => {
    const list = (n: number) =>
      Array.from({ length: n }, (_, i) => ({ name: `fake-${i}`, description: "Fake command" }));
    const commands = ofKind(
      await once([
        { sessionUpdate: "available_commands_update", availableCommands: list(MAX_COMMANDS) },
        { sessionUpdate: "available_commands_update", availableCommands: list(MAX_COMMANDS + 1) },
        {
          sessionUpdate: "available_commands_update",
          availableCommands: [
            {
              name: repeat("n", MAX_COMMAND_NAME_CHARS),
              description: repeat("d", MAX_COMMAND_DESCRIPTION_CHARS),
              input: { hint: repeat("h", MAX_COMMAND_HINT_CHARS) },
            },
            {
              name: repeat("m", MAX_COMMAND_NAME_CHARS + 1),
              description: repeat("e", MAX_COMMAND_DESCRIPTION_CHARS + 1),
              input: { hint: repeat("i", MAX_COMMAND_HINT_CHARS + 1) },
            },
          ],
        },
      ]),
      "commands",
    );
    expect(commands.map((c) => c.commands.length)).toEqual([MAX_COMMANDS, MAX_COMMANDS, 2]);
    expect(commands[1].commands.at(-1).name).toBe(`fake-${MAX_COMMANDS - 1}`);
    expect(commands[2].commands).toEqual([
      {
        name: repeat("n", MAX_COMMAND_NAME_CHARS),
        description: repeat("d", MAX_COMMAND_DESCRIPTION_CHARS),
        argumentHint: repeat("h", MAX_COMMAND_HINT_CHARS),
      },
      {
        name: repeat("m", MAX_COMMAND_NAME_CHARS),
        description: repeat("e", MAX_COMMAND_DESCRIPTION_CHARS),
        argumentHint: repeat("i", MAX_COMMAND_HINT_CHARS),
      },
    ]);
  });

  it("MAX_NOTICE_CHARS", async () => {
    const notice = (title: string) => ({ sessionUpdate: "notice", title, severity: "info" });
    const events = await once([
      notice(repeat("n", MAX_NOTICE_CHARS)),
      notice(repeat("o", MAX_NOTICE_CHARS + 1)),
    ]);
    expect(ofKind(events, "notice").map((n) => n.text)).toEqual([
      repeat("n", MAX_NOTICE_CHARS),
      repeat("o", MAX_NOTICE_CHARS),
    ]);
  });

  it("MAX_DIFF_BYTES", async () => {
    const exact = repeat("d", MAX_DIFF_BYTES);
    const uses = toolUses(
      await once([
        call("d-1", "edit", "Fake exact", { content: [diff("/tmp/alpha/d.txt", null, exact)] }),
      ]),
    );
    expect(uses[0].name).toBe("Write");
    expect(uses[0].input.content).toBe(exact);
    expect(uses[0].input.note).toBeUndefined();
  }, 30_000);

  it("MAX_INFO_CHARS", async () => {
    const info = async (name: string, version: string) => {
      const run = await open({ initialize: { protocolVersion: 1, agentInfo: { name, version } } });
      await ready(run);
      return ofKind(run.events, "ready")[0].agent;
    };
    expect(await info(repeat("a", MAX_INFO_CHARS), repeat("v", MAX_INFO_CHARS + 1))).toEqual({
      name: repeat("a", MAX_INFO_CHARS),
      version: repeat("v", MAX_INFO_CHARS),
    });
    expect(await info(repeat("b", MAX_INFO_CHARS + 1), repeat("w", MAX_INFO_CHARS))).toEqual({
      name: repeat("b", MAX_INFO_CHARS),
      version: repeat("w", MAX_INFO_CHARS),
    });
  });

  it("SESSION_ID", async () => {
    const opened = async (sessionId: string) => {
      const run = await open({ session: { sessionId } });
      await until(() =>
        expect(run.events.some((e) => e.kind === "ready" || e.kind === "closed")).toBe(true),
      );
      await sleep(100);
      return run.events;
    };
    const longest = repeat("s", 128);
    const accepted = await opened(longest);
    expect(ofKind(accepted, "ready")[0].agentSessionId).toBe(longest);
    for (const id of [repeat("s", 129), ".alpha", "fake id"]) {
      const events = await opened(id);
      expect(ofKind(events, "ready")).toEqual([]);
      expect(ofKind(events, "error")).toEqual([
        expect.objectContaining({ kind: "error", message: TEXT.invalidSessionId }),
      ]);
      expect(events.at(-1)?.kind).toBe("closed");
    }
  });
});
