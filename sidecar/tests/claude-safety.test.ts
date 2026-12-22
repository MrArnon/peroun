import { expect, test } from "vitest";
import { createMapState, mapMessage } from "../src/claude/map.js";
import { createRequestBridge } from "../src/claude/requests.js";
import { createMockBackend } from "../src/mock-backend.js";
import type { AgentEvent, AgentResponse } from "../src/protocol.js";
import { createServer } from "../src/server.js";

type Opts = { suggestions?: unknown[]; suppressAlwaysAllowRule?: boolean; decisionReason?: string };

const setup = () => {
  const events: AgentEvent[] = [];
  const bridge = createRequestBridge((e) => events.push(e));
  const ask = (tool: string, input: unknown, opts: Opts = {}) => {
    const p = bridge.canUseTool(tool, input, { signal: new AbortController().signal, ...opts });
    const e = events[events.length - 1] as { requestId: string };
    return { p, id: e.requestId };
  };
  return { events, bridge, ask };
};

const bad = (v: unknown) => v as AgentResponse;

test.each([
  ["missing decision", { kind: "permission" }],
  ["Deny", { kind: "permission", decision: "Deny" }],
  ["allow_once", { kind: "permission", decision: "allow_once" }],
  ["null decision", { kind: "permission", decision: null }],
  ["plan kind", { kind: "plan", approve: true }],
  ["question kind", { kind: "question", answers: {} }],
])("permission is denied for %s", async (_n, response) => {
  const { bridge, ask } = setup();
  const { p, id } = ask("Bash", { command: "ls" });
  bridge.respond(id, bad(response));
  expect(await p).toMatchObject({ behavior: "deny" });
});

test.each(["false", "no", 1, undefined, null])(
  "plan is rejected for approve %j",
  async (approve) => {
    const { bridge, ask } = setup();
    const { p, id } = ask("ExitPlanMode", { plan: "x" });
    bridge.respond(id, bad({ kind: "plan", approve }));
    expect(await p).toMatchObject({ behavior: "deny" });
  },
);

test("plan with a mismatched kind is denied", async () => {
  const { bridge, ask } = setup();
  const { p, id } = ask("ExitPlanMode", { plan: "x" });
  bridge.respond(id, { kind: "permission", decision: "allowOnce" });
  expect(await p).toMatchObject({ behavior: "deny" });
});

test.each([
  ["non-string answer", { q: 1 }],
  ["array", ["a"]],
  ["null", null],
  ["missing", undefined],
])("question is denied for %s answers", async (_n, answers) => {
  const { bridge, ask } = setup();
  const { p, id } = ask("AskUserQuestion", { questions: [] });
  bridge.respond(id, bad({ kind: "question", answers }));
  expect(await p).toMatchObject({ behavior: "deny" });
});

test("question with a mismatched kind is denied", async () => {
  const { bridge, ask } = setup();
  const { p, id } = ask("AskUserQuestion", { questions: [] });
  bridge.respond(id, { kind: "plan", approve: true });
  expect(await p).toMatchObject({ behavior: "deny" });
});

test("suppressAlwaysAllowRule hides always-allow and never applies rules", async () => {
  const { events, bridge, ask } = setup();
  const suggestions = [{ type: "addRules" }];
  const { p, id } = ask("Bash", { command: "ls" }, { suggestions, suppressAlwaysAllowRule: true });
  expect(events[0]).toMatchObject({ kind: "permissionRequest", canAllowAlways: false });
  bridge.respond(id, { kind: "permission", decision: "allowAlways" });
  const r = (await p) as { behavior: string; updatedPermissions?: unknown };
  expect(r.behavior).toBe("allow");
  expect(r.updatedPermissions).toBeUndefined();
});

test("always-allow without suggestions applies no rules", async () => {
  const { bridge, ask } = setup();
  const { p, id } = ask("Bash", { command: "ls" });
  bridge.respond(id, { kind: "permission", decision: "allowAlways" });
  expect(await p).not.toHaveProperty("updatedPermissions");
});

test("decisionReason is passed as the reason", () => {
  const { events, ask } = setup();
  ask("Bash", {}, { decisionReason: "needs approval" });
  expect(events[0]).toMatchObject({ reason: "needs approval" });
});

test("a response to an unknown id is ignored", () => {
  const { bridge } = setup();
  expect(() => bridge.respond("req-99", { kind: "plan", approve: true })).not.toThrow();
});

test("an already aborted signal denies without a request", async () => {
  const { events, bridge } = setup();
  const c = new AbortController();
  c.abort();
  expect(await bridge.canUseTool("Bash", {}, { signal: c.signal })).toMatchObject({
    behavior: "deny",
  });
  expect(events).toEqual([]);
});

const map = (m: unknown, s = createMapState()) => mapMessage(m, s);

test("nothing is dropped silently", () => {
  expect(map({ type: "user", message: { content: "[Request interrupted by user]" } })).toEqual([
    { kind: "other", type: "user" },
  ]);
  expect(map({ type: "stream_event", event: "oops" })).toEqual([
    { kind: "other", type: "stream_event" },
  ]);
  expect(
    map({
      type: "stream_event",
      event: { type: "content_block_delta", delta: { type: "text_delta" } },
    }),
  ).toEqual([{ kind: "other", type: "stream_event" }]);
  expect(map("junk")).toEqual([{ kind: "other", type: "unknown" }]);
});

test("known stream events without content stay silent", () => {
  expect(map({ type: "stream_event", event: { type: "message_stop" } })).toEqual([]);
});

test("mode changes are reported once", () => {
  const s = createMapState();
  map({ type: "system", subtype: "init", permissionMode: "default" }, s);
  expect(
    map({ type: "system", subtype: "status", status: "requesting", permissionMode: "default" }, s),
  ).toEqual([{ kind: "other", type: "system/status" }]);
  expect(map({ type: "system", subtype: "status", permissionMode: "plan" }, s)).toEqual([
    { kind: "modeChanged", mode: "plan" },
  ]);
  expect(map({ type: "system", subtype: "status", permissionMode: "plan" }, s)).toHaveLength(1);
  expect(map({ type: "system", subtype: "status", compact_error: "failed" }, s)).toEqual([
    { kind: "notice", text: "failed" },
  ]);
});

test("notices from hooks, informational and local command output", () => {
  expect(map({ type: "system", subtype: "hook_response", output: "", stderr: "bad" })).toEqual([
    { kind: "notice", text: "bad" },
  ]);
  expect(map({ type: "system", subtype: "local_command_output", content: "out" })).toEqual([
    { kind: "notice", text: "out" },
  ]);
  expect(map({ type: "system", subtype: "informational", content: "" })).toEqual([
    { kind: "other", type: "system/informational" },
  ]);
});

test("error results use the errors as text", () => {
  expect(
    map({ type: "result", is_error: true, num_turns: 1, duration_ms: 1, errors: ["a", "b"] }),
  ).toEqual([{ kind: "turnEnd", isError: true, durationMs: 1, text: "a\nb" }]);
});

test.each([
  ["no kind", { decision: "allowOnce" }],
  ["bad decision", { kind: "permission", decision: "Allow" }],
  ["bad message", { kind: "permission", decision: "deny", message: 5 }],
  ["bad answers", { kind: "question", answers: { q: 1 } }],
  ["string approve", { kind: "plan", approve: "false" }],
  ["bad feedback", { kind: "plan", approve: false, feedback: 3 }],
])("server rejects a bad response shape: %s", async (_n, response) => {
  const backend = createMockBackend();
  const out: string[] = [];
  const server = createServer(backend, (l) => out.push(l));
  const call = (id: number, method: string, params: unknown) =>
    server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
  await call(1, "session/start", { sessionKey: "k", cwd: "/tmp", claudePath: "/c" });
  out.length = 0;
  await call(2, "session/respond", { sessionKey: "k", requestId: "r", response });
  const reply = JSON.parse(out[0] ?? "{}") as { error?: { code: number } };
  expect(reply.error?.code).toBe(-32602);
  expect(backend.sessions[0]?.responses).toEqual([]);
});
