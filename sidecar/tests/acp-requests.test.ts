import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, expect, test, vi } from "vitest";
import { createAcpBackend } from "../src/acp/backend.js";
import {
  MAX_EVENT_BYTES,
  MAX_OPEN_PERMISSIONS,
  MAX_PERIOD_EVENT_BYTES,
  MAX_PERIOD_EVENTS,
  TEXT,
} from "../src/acp/types.js";
import type { AgentSession } from "../src/backend.js";

vi.setConfig({ testTimeout: 60_000, hookTimeout: 30_000 });

type Dict = Record<string, unknown>;
type Ev = Dict & { kind: string };
type Decision = "allowOnce" | "allowAlways" | "deny";

const FAKE = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));
const AUTH_INIT = {
  protocolVersion: 1,
  agentCapabilities: { loadSession: true },
  authMethods: [{ id: "fake-login", name: "Fake login", description: "Opens a fake page" }],
  agentInfo: { name: "fake-agent", version: "0.0.1" },
};
const FAKE_LOGIN = {
  id: "fake-login",
  name: "Fake login",
  description: "Opens a fake page",
  terminal: false,
  args: [],
  env: {},
};

const opened: { session: AgentSession; dir: string }[] = [];

afterEach(async () => {
  for (const { session, dir } of opened.splice(0)) {
    await Promise.race([session.close().catch(() => {}), new Promise((r) => setTimeout(r, 5_000))]);
    rmSync(dir, { recursive: true, force: true });
  }
});

const open = async (scenario: Dict, opts: { light?: boolean } = {}) => {
  const dir = mkdtempSync(join(tmpdir(), "peroun-acp-requests-"));
  const logPath = join(dir, "fake-agent.log");
  const file = join(dir, "scenario.json");
  writeFileSync(file, JSON.stringify({ ...scenario, log: logPath }));
  const events: Ev[] = [];
  const emit = (e: unknown) => {
    const ev = e as Ev;
    const heavy = ev.kind === "plan" || ev.kind === "textDelta";
    events.push(opts.light && heavy ? { kind: ev.kind } : ev);
  };
  const params = {
    sessionKey: "k1",
    cwd: dir,
    agent: { program: process.execPath, args: [FAKE, file], name: "fake-agent" },
  };
  const session = await createAcpBackend().start(params as never, emit as never);
  opened.push({ session, dir });
  const received = (): Dict[] =>
    existsSync(logPath)
      ? readFileSync(logPath, "utf8")
          .split("\n")
          .filter((line) => line !== "")
          .map((line) => (JSON.parse(line) as { received?: Dict }).received)
          .filter((m): m is Dict => m !== undefined)
      : [];
  const sent = (method: string) => received().filter((m) => m.method === method);
  const answers = () => received().filter((m) => m.method === undefined);
  const outcomeOf = (id: string) =>
    (answers().find((m) => m.id === id)?.result as Dict | undefined)?.outcome;
  const ofKind = (kind: string) => events.filter((e) => e.kind === kind);
  const waitKind = (kind: string, n = 1, timeout = 15_000) =>
    vi.waitFor(
      () => {
        const list = ofKind(kind);
        if (list.length < n) throw new Error(`waiting for ${n} ${kind}, have ${list.length}`);
        return list;
      },
      { timeout, interval: 10 },
    );
  const decide = (e: Ev | undefined, decision: Decision) =>
    session.respond(String(e?.requestId), { kind: "permission", decision });
  return { session, events, received, sent, answers, outcomeOf, ofKind, waitKind, decide };
};

const RUN_CALL = { toolCallId: "t-run", title: "ls /tmp/alpha", kind: "execute" };
const ALL = [
  { optionId: "opt-once", name: "Allow once", kind: "allow_once" },
  { optionId: "opt-always", name: "Allow always", kind: "allow_always" },
  { optionId: "opt-reject", name: "Reject", kind: "reject_once" },
  { optionId: "opt-reject-always", name: "Reject always", kind: "reject_always" },
];
const ask = (options: unknown[], toolCall: Dict = RUN_CALL, extra: Dict = {}) => ({
  request: { method: "session/request_permission", params: { toolCall, options, ...extra } },
});
const rawAsk = (id: string) => ({
  raw: `${JSON.stringify({
    jsonrpc: "2.0",
    id,
    method: "session/request_permission",
    params: { sessionId: "s-1", toolCall: RUN_CALL, options: ALL },
  })}\n`,
});
const text = (t: string) => ({
  update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: t } },
});
const selected = (optionId: string) => ({ outcome: "selected", optionId });
const CANCELLED = { outcome: "cancelled" };
// Each plan event is over 8 KB of JSON, so MAX_PERIOD_EVENTS of them pass MAX_PERIOD_EVENT_BYTES.
const BIG_ENTRIES = Array.from({ length: 8 }, (_, i) => ({
  content: `${i}${"x".repeat(949)}`,
  priority: "high",
  status: "pending",
}));
const BIG_PLAN = { sessionUpdate: "plan", entries: BIG_ENTRIES };
const floodOf = (when: "start" | "prompt") => ({
  count: MAX_PERIOD_EVENTS + 1,
  update: BIG_PLAN,
  when,
});

test("permission_requests_become_cards", async () => {
  const s = await open({
    turn: [
      ask(ALL),
      {
        update: {
          sessionUpdate: "tool_call",
          toolCallId: "t-2",
          title: "Edit /tmp/alpha/one.txt",
          kind: "edit",
          status: "pending",
          content: [{ type: "diff", path: "/tmp/alpha/one.txt", oldText: "one", newText: "two" }],
        },
      },
      ask([ALL[0], ALL[2]], { toolCallId: "t-2" }),
    ],
  });
  await s.session.prompt("go");
  const [first] = await s.waitKind("permissionRequest");
  expect(first).toMatchObject({
    kind: "permissionRequest",
    toolName: "Run",
    input: { title: "ls /tmp/alpha", kind: "execute", command: "ls /tmp/alpha" },
    canAllowAlways: true,
  });
  expect(String(first?.requestId)).toMatch(/^p-\d+$/);
  s.decide(first, "allowOnce");
  const second = (await s.waitKind("permissionRequest", 2))[1];
  expect(second).toMatchObject({
    toolName: "Edit",
    input: {
      title: "Edit /tmp/alpha/one.txt",
      kind: "edit",
      file_path: "/tmp/alpha/one.txt",
      old_string: "one",
      new_string: "two",
    },
    canAllowAlways: false,
  });
  expect(second?.requestId).not.toBe(first?.requestId);
  s.decide(second, "deny");
  await s.waitKind("turnEnd");
});

const opt = (optionId: string, kind: string) => ({ optionId, name: `Fake ${optionId}`, kind });

test("answers_pick_the_matching_option", async () => {
  const mixed = [
    opt("ra-1", "reject_always"),
    opt("aa-1", "allow_always"),
    opt("ao-1", "allow_once"),
    opt("ro-1", "reject_once"),
    opt("ao-2", "allow_once"),
    opt("aa-2", "allow_always"),
    opt("ro-2", "reject_once"),
  ];
  const s = await open({ turn: [ask(mixed), ask(mixed), ask(mixed)] });
  await s.session.prompt("go");
  const decisions: Decision[] = ["allowOnce", "allowAlways", "deny"];
  for (const [i, decision] of decisions.entries()) {
    const list = await s.waitKind("permissionRequest", i + 1);
    s.decide(list[i], decision);
  }
  await s.waitKind("turnEnd");
  expect(s.answers().map((m) => (m.result as Dict | undefined)?.outcome)).toEqual([
    selected("ao-1"),
    selected("aa-1"),
    selected("ro-1"),
  ]);
});

test("missing_kinds_offer_only_what_is_there", async () => {
  const onceAndNever = [opt("once", "allow_once"), opt("never", "reject_always")];
  const allowsOnly = [opt("once", "allow_once"), opt("always", "allow_always")];
  const s = await open({
    turn: [ask(onceAndNever), ask(onceAndNever), ask(allowsOnly), ask([opt("no", "reject_once")])],
  });
  await s.session.prompt("go");
  const plan: Decision[] = ["allowAlways", "deny", "deny", "allowOnce"];
  for (const [i, decision] of plan.entries()) {
    const list = await s.waitKind("permissionRequest", i + 1);
    s.decide(list[i], decision);
  }
  await s.waitKind("turnEnd");
  const cards = s.ofKind("permissionRequest");
  expect(cards.map((e) => e.canAllowAlways)).toEqual([false, false, true, false]);
  expect(s.answers().map((m) => (m.result as Dict | undefined)?.outcome)).toEqual([
    selected("once"),
    selected("never"),
    CANCELLED,
    CANCELLED,
  ]);
});

test("requests_without_options_are_cancelled", async () => {
  const s = await open({ turn: [ask([]), text("after the request")] });
  await s.session.prompt("go");
  await s.waitKind("turnEnd");
  expect(s.ofKind("permissionRequest")).toEqual([]);
  expect(s.answers().map((m) => (m.result as Dict | undefined)?.outcome)).toEqual([CANCELLED]);
});

test("requests_for_other_sessions_are_cancelled", async () => {
  const s = await open({ turn: [ask(ALL, RUN_CALL, { sessionId: "other-9" })] });
  await s.session.prompt("go");
  await s.waitKind("turnEnd");
  expect(s.ofKind("permissionRequest")).toEqual([]);
  expect(s.answers().map((m) => (m.result as Dict | undefined)?.outcome)).toEqual([CANCELLED]);
});

test("too_many_open_requests_are_cancelled", async () => {
  const ids = Array.from({ length: MAX_OPEN_PERMISSIONS + 1 }, (_, i) => `r-${i + 1}`);
  const s = await open({ turn: [...ids.map(rawAsk), { delayMs: 30_000 }] });
  await s.session.prompt("go");
  await s.waitKind("permissionRequest", MAX_OPEN_PERMISSIONS);
  const last = ids[MAX_OPEN_PERMISSIONS] ?? "";
  await vi.waitFor(() => expect(s.outcomeOf(last)).toEqual(CANCELLED), { timeout: 10_000 });
  await new Promise((r) => setTimeout(r, 200));
  expect(s.ofKind("permissionRequest")).toHaveLength(MAX_OPEN_PERMISSIONS);
  for (const id of ids.slice(0, MAX_OPEN_PERMISSIONS)) expect(s.outcomeOf(id)).toBeUndefined();
});

test("interrupt_answers_open_requests_cancelled", async () => {
  const s = await open({ turn: [rawAsk("r-1"), rawAsk("r-2"), { delayMs: 30_000 }] });
  await s.session.prompt("go");
  const cards = await s.waitKind("permissionRequest", 2);
  await s.session.interrupt();
  await vi.waitFor(
    () => {
      expect(s.outcomeOf("r-1")).toEqual(CANCELLED);
      expect(s.outcomeOf("r-2")).toEqual(CANCELLED);
    },
    { timeout: 10_000 },
  );
  const cancelled = await s.waitKind("requestCancelled", 2);
  expect(cancelled.map((e) => e.requestId).sort()).toEqual(cards.map((e) => e.requestId).sort());
});

test("permission_requests_pass_the_budgets", async () => {
  const planEvent = { kind: "plan", entries: BIG_ENTRIES };
  expect(Buffer.byteLength(JSON.stringify(planEvent)) * MAX_PERIOD_EVENTS).toBeGreaterThan(
    MAX_PERIOD_EVENT_BYTES,
  );
  const flooded = await open({ flood: floodOf("prompt"), turn: [ask(ALL)] }, { light: true });
  await flooded.session.prompt("go");
  const [card] = await flooded.waitKind("permissionRequest", 1, 60_000);
  expect(card).toMatchObject({ toolName: "Run", canAllowAlways: true });
  flooded.decide(card, "allowOnce");
  await vi.waitFor(
    () =>
      expect(flooded.answers().map((m) => (m.result as Dict | undefined)?.outcome)).toEqual([
        selected("opt-once"),
      ]),
    { timeout: 10_000 },
  );

  const quotes = '"'.repeat(3 * 1024 * 1024);
  const half = quotes.length / 2;
  const bigCall = {
    toolCallId: "t-big",
    title: "Edit /tmp/alpha/big.txt",
    kind: "edit",
    content: [
      {
        type: "diff",
        path: "/tmp/alpha/big.txt",
        oldText: quotes.slice(0, half),
        newText: quotes.slice(half),
      },
    ],
  };
  const big = await open({ turn: [ask(ALL, bigCall)] });
  await big.session.prompt("go");
  const [bigCard] = await big.waitKind("permissionRequest", 1, 30_000);
  expect(Buffer.byteLength(JSON.stringify(bigCard))).toBeLessThanOrEqual(MAX_EVENT_BYTES);
  const input = bigCard?.input as Dict;
  expect(input).toMatchObject({ title: "Edit /tmp/alpha/big.txt", kind: "edit" });
  // Escaped, the capped diff texts stay under MAX_EVENT_BYTES; reduced, only the two fields stay.
  if (Object.keys(input).length > 2) expect(`${input.old_string}${input.new_string}`).toBe(quotes);
  else expect(input).toEqual({ title: "Edit /tmp/alpha/big.txt", kind: "edit" });
  big.decide(bigCard, "allowOnce");
  await vi.waitFor(() => expect(big.answers()).toHaveLength(1), { timeout: 10_000 });
  expect(big.outcomeOf("fake-1")).toEqual(selected("opt-once"));
});

const AUTH = { authRequired: true, initialize: AUTH_INIT };
const settle = (ms = 300) => new Promise((r) => setTimeout(r, ms));
const rpcRejection = async (p: Promise<unknown> | undefined, code: number, words: RegExp) => {
  const err = (await p?.then(
    () => undefined,
    (e: unknown) => e,
  )) as (Error & { code?: number }) | undefined;
  expect(err).toBeInstanceOf(Error);
  expect(err?.code === code || words.test(err?.message ?? "")).toBe(true);
};

test("auth_required_passes_the_budgets", async () => {
  const s = await open({ ...AUTH, flood: floodOf("start") }, { light: true });
  const [card] = await s.waitKind("authRequired", 1, 60_000);
  expect(card).toEqual({ kind: "authRequired", methods: [FAKE_LOGIN] });
  await s.session.authenticate?.("fake-login");
  await s.waitKind("ready", 1, 30_000);
});

test("auth_required_sends_methods", async () => {
  const s = await open(AUTH);
  const [card] = await s.waitKind("authRequired");
  expect(card).toEqual({ kind: "authRequired", methods: [FAKE_LOGIN] });
  await settle();
  expect(s.ofKind("ready")).toEqual([]);
  expect(s.ofKind("closed")).toEqual([]);
});

test("any_minus_32000_asks_to_sign_in", async () => {
  const signIn = await open({
    initialize: AUTH_INIT,
    errors: {
      "session/new": {
        code: -32000,
        message: "Sign in to fake-service to continue.",
        data: { reason: "fake" },
      },
    },
  });
  const [card] = await signIn.waitKind("authRequired");
  expect(card).toEqual({ kind: "authRequired", methods: [FAKE_LOGIN] });
  expect(signIn.ofKind("error")).toEqual([]);
  expect(signIn.ofKind("ready")).toEqual([]);

  const failing = await open({
    initialize: AUTH_INIT,
    errors: { "session/new": { code: -32603, message: "Fake failure" } },
  });
  await failing.waitKind("error");
  await failing.waitKind("closed");
  expect(failing.ofKind("authRequired")).toEqual([]);
});

test("authenticate_then_open_again", async () => {
  const s = await open(AUTH);
  await s.waitKind("authRequired");
  await s.session.authenticate?.("fake-login");
  await s.waitKind("ready");
  const methods = s.received().map((m) => m.method);
  const signedAt = methods.indexOf("authenticate");
  expect(signedAt).toBeGreaterThan(-1);
  expect(s.sent("authenticate").map((m) => (m.params as Dict).methodId)).toEqual(["fake-login"]);
  expect(methods.lastIndexOf("session/new")).toBeGreaterThan(signedAt);
  expect(s.sent("session/new")).toHaveLength(2);
  expect(s.ofKind("authRequired")).toHaveLength(1);
});

test("authenticate_answers_at_once", async () => {
  const slow = await open({ ...AUTH, delayMs: { authenticate: 2_000 } });
  await slow.waitKind("authRequired");
  const startedAt = Date.now();
  await slow.session.authenticate?.("fake-login");
  expect(Date.now() - startedAt).toBeLessThan(1_500);
  expect(slow.ofKind("ready")).toEqual([]);
  await expect(slow.session.authenticate?.("fake-login")).rejects.toThrow(TEXT.busy);
  await slow.waitKind("ready", 1, 15_000);
  expect(Date.now() - startedAt).toBeGreaterThanOrEqual(1_900);
  expect(slow.sent("authenticate")).toHaveLength(1);

  const failing = await open({
    ...AUTH,
    errors: { authenticate: { code: -32001, message: "Fake sign-in failure" } },
  });
  await failing.waitKind("authRequired");
  await failing.session.authenticate?.("fake-login");
  await failing.waitKind("authRequired", 2);
  const notices = failing.ofKind("notice").map((e) => String(e.text));
  expect(notices.some((t) => t.startsWith(TEXT.signInFailed("")))).toBe(true);
  expect(failing.ofKind("ready")).toEqual([]);

  const wrong = await open(AUTH);
  await wrong.waitKind("authRequired");
  const wrongAt = Date.now();
  await rpcRejection(wrong.session.authenticate?.("fake-unlisted"), -32602, /invalid params/i);
  expect(Date.now() - wrongAt).toBeLessThan(500);
  await settle();
  expect(wrong.sent("authenticate")).toEqual([]);
});

test("try_again_opens_again", async () => {
  const s = await open(AUTH);
  await s.waitKind("authRequired");
  await s.session.authenticate?.("");
  await vi.waitFor(() => expect(s.sent("session/new")).toHaveLength(2), { timeout: 10_000 });
  await s.waitKind("authRequired", 2);
  expect(s.sent("authenticate")).toEqual([]);
});

test("prompts_wait_while_signing_in", async () => {
  const s = await open({ ...AUTH, delayMs: { authenticate: 500 } });
  await s.waitKind("authRequired");
  await s.session.authenticate?.("fake-login");
  await s.session.prompt("held while signing in");
  expect(s.ofKind("promptBlocked")).toEqual([]);
  expect(s.sent("session/prompt")).toEqual([]);
  await s.waitKind("ready");
  await vi.waitFor(() => expect(s.sent("session/prompt")).toHaveLength(1), { timeout: 10_000 });
  const methods = s.received().map((m) => m.method);
  expect(methods.indexOf("session/prompt")).toBeGreaterThan(methods.lastIndexOf("session/new"));
  expect(JSON.stringify(s.sent("session/prompt")[0]?.params)).toContain("held while signing in");
  await s.waitKind("turnEnd");
  expect(s.ofKind("promptBlocked")).toEqual([]);
});
