import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, test, vi } from "vitest";
import { createAcpBackend } from "../src/acp/backend.js";
import { decodeAuthMethods } from "../src/acp/decode-common.js";
import {
  MAX_AUTH_METHODS,
  MAX_MODE_DESCRIPTION_CHARS,
  MAX_MODE_ID_CHARS,
  MAX_MODE_NAME_CHARS,
  MAX_MODES,
  MAX_OPTION_DESCRIPTION_CHARS,
  MAX_OPTION_ID_CHARS,
  MAX_OPTION_NAME_CHARS,
  MAX_OPTION_VALUE_CHARS,
  MAX_OPTION_VALUES,
  MAX_OPTIONS,
  MAX_PERMISSION_OPTION_NAME_CHARS,
  MAX_PERMISSION_OPTIONS,
  TEXT,
} from "../src/acp/types.js";
import type { AgentSession } from "../src/backend.js";

vi.setConfig({ testTimeout: 60_000, hookTimeout: 30_000 });

type Dict = Record<string, unknown>;
type Ev = Dict & { kind: string };
type Decision = "allowOnce" | "allowAlways" | "deny";

const FAKE = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));
const opened: { session: AgentSession; dir: string }[] = [];

afterEach(async () => {
  for (const { session, dir } of opened.splice(0)) {
    await Promise.race([session.close().catch(() => {}), new Promise((r) => setTimeout(r, 5_000))]);
    rmSync(dir, { recursive: true, force: true });
  }
});

const open = async (scenario: Dict, opts: { light?: boolean } = {}) => {
  const dir = mkdtempSync(join(tmpdir(), "peroun-acp-options-"));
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

const SESSION_FIXTURE = fileURLToPath(
  new URL("../../fixtures/acp/scenarios/session.json", import.meta.url),
);
const SESSION = JSON.parse(readFileSync(SESSION_FIXTURE, "utf8")) as { session: Dict };
const ASK_MODES = [
  { id: "ask", name: "Ask", description: "Asks before each change" },
  { id: "code", name: "Code", description: null },
];
const FAKE_MODELS = [
  { value: "fake-small", displayName: "Fake small", description: "", effortLevels: [] },
  { value: "fake-large", displayName: "Fake large", description: "Slower", effortLevels: [] },
];
const UNSTABLE_MODELS = {
  currentModelId: "fake-small",
  availableModels: [
    { modelId: "fake-small", name: "Fake small" },
    { modelId: "fake-large", name: "Fake large", description: "Slower" },
  ],
};
const withSession = (session: Dict, extra: Dict = {}) => ({
  session: { sessionId: "alpha-1", ...session },
  ...extra,
});
const turnOf = (...updates: Dict[]) => ({ turn: updates.map((update) => ({ update })) });

test("modes_become_agent_modes", async () => {
  const s = await open(SESSION);
  const [modes] = await s.waitKind("agentModes");
  expect(modes).toEqual({ kind: "agentModes", current: "ask", modes: ASK_MODES, configId: null });
  const kinds = s.events.map((e) => e.kind);
  expect(kinds.indexOf("ready")).toBeGreaterThan(-1);
  expect(kinds.indexOf("agentModes")).toBeGreaterThan(kinds.indexOf("ready"));
  await new Promise((r) => setTimeout(r, 200));
  expect(s.sent("session/set_mode")).toEqual([]);
});

test("only_listed_modes_are_sent", async () => {
  const s = await open(SESSION);
  await s.waitKind("agentModes");
  await s.session.setAgentMode?.("code");
  await vi.waitFor(() => expect(s.sent("session/set_mode")).toHaveLength(1));
  expect(s.sent("session/set_mode")[0]?.params).toEqual({ sessionId: "alpha-1", modeId: "code" });
  await vi.waitFor(() => expect(s.ofKind("agentModes").at(-1)).toMatchObject({ current: "code" }));
  await expect(s.session.setAgentMode?.("fake-missing")).rejects.toThrow(TEXT.noSuchMode);
  await new Promise((r) => setTimeout(r, 100));
  expect(s.sent("session/set_mode")).toHaveLength(1);
});

test("mode_updates_follow", async () => {
  const s = await open({
    ...SESSION,
    ...turnOf({ sessionUpdate: "current_mode_update", currentModeId: "code" }),
  });
  await s.waitKind("agentModes");
  await s.session.prompt("go");
  await s.waitKind("turnEnd");
  expect(s.ofKind("modeChanged")).toEqual([{ kind: "modeChanged", mode: "code" }]);
  expect(s.ofKind("agentModes").at(-1)).toEqual({
    kind: "agentModes",
    current: "code",
    modes: ASK_MODES,
    configId: null,
  });
});

test("model_options_become_models", async () => {
  const s = await open(SESSION);
  const [models] = await s.waitKind("models");
  expect(models).toEqual({
    kind: "models",
    models: FAKE_MODELS,
    current: "fake-small",
    effort: null,
  });
  expect(s.ofKind("ready")[0]).toMatchObject({ model: "Fake small" });
});

test("set_model_uses_config_option", async () => {
  const s = await open(SESSION);
  await s.waitKind("models");
  await s.session.setModel("fake-large");
  await vi.waitFor(() => expect(s.sent("session/set_config_option")).toHaveLength(1));
  expect(s.sent("session/set_config_option")[0]?.params).toEqual({
    sessionId: "alpha-1",
    configId: "model",
    value: "fake-large",
  });
  expect(s.sent("session/set_model")).toEqual([]);
});

test("unstable_models_fall_back_to_set_model", async () => {
  const s = await open(withSession({ models: UNSTABLE_MODELS }));
  const [models] = await s.waitKind("models");
  expect(models).toEqual({
    kind: "models",
    models: FAKE_MODELS,
    current: "fake-small",
    effort: null,
  });
  await s.session.setModel("fake-large");
  await vi.waitFor(() => expect(s.sent("session/set_model")).toHaveLength(1));
  expect(s.sent("session/set_model")[0]?.params).toEqual({
    sessionId: "alpha-1",
    modelId: "fake-large",
  });
  expect(s.sent("session/set_config_option")).toEqual([]);
});

test("models_carry_no_effort", async () => {
  const fromOption = await open(SESSION);
  const fromField = await open(withSession({ models: UNSTABLE_MODELS }));
  await fromOption.waitKind("models");
  await fromField.waitKind("models");
  await fromOption.session.setModel("fake-large");
  await fromField.session.setModel("fake-large");
  await new Promise((r) => setTimeout(r, 200));
  const all = [...fromOption.ofKind("models"), ...fromField.ofKind("models")];
  expect(all.length).toBeGreaterThanOrEqual(2);
  for (const e of all) expect(e.effort).toBeNull();
});

const SPEED = {
  id: "speed",
  name: "Speed",
  type: "select",
  category: "other",
  currentValue: "fast",
  options: [
    { value: "fast", name: "Fast" },
    { value: "slow", name: "Slow", description: "Careful" },
  ],
};
const VERBOSE = {
  id: "verbose",
  name: "Verbose",
  description: "Prints more",
  type: "boolean",
  category: "other",
  currentValue: false,
};
const SLIDER = { id: "slider", name: "Slider", type: "fake-slider", currentValue: 3 };
const SPEED_OPTION = {
  type: "select",
  id: "speed",
  name: "Speed",
  description: null,
  category: "other",
  current: "fast",
  values: [
    { value: "fast", name: "Fast", description: null },
    { value: "slow", name: "Slow", description: "Careful" },
  ],
};
const VERBOSE_OPTION = {
  type: "boolean",
  id: "verbose",
  name: "Verbose",
  description: "Prints more",
  category: "other",
  current: false,
};

test("other_options_and_their_answers", async () => {
  const updated = [
    {
      ...SPEED,
      currentValue: "slow",
      options: [...SPEED.options, { value: "warp", name: "Warp" }],
    },
    { ...VERBOSE, currentValue: true },
  ];
  const s = await open(
    withSession(
      { configOptions: [SPEED, VERBOSE, SLIDER] },
      turnOf({ sessionUpdate: "config_option_update", configOptions: updated }),
    ),
  );
  const [first] = await s.waitKind("configOptions");
  expect(first).toEqual({ kind: "configOptions", options: [SPEED_OPTION, VERBOSE_OPTION] });
  await s.session.prompt("go");
  await s.waitKind("turnEnd");
  expect(s.ofKind("configOptions").at(-1)?.options).toEqual([
    {
      ...SPEED_OPTION,
      current: "slow",
      values: [...SPEED_OPTION.values, { value: "warp", name: "Warp", description: null }],
    },
    { ...VERBOSE_OPTION, current: true },
  ]);

  const before = s.ofKind("configOptions").length;
  await s.session.setConfig?.("speed", "fast");
  await vi.waitFor(() => expect(s.ofKind("configOptions").length).toBeGreaterThan(before));
  expect(s.ofKind("configOptions").at(-1)?.options).toEqual([SPEED_OPTION, VERBOSE_OPTION]);
  await s.session.setConfig?.("verbose", true);
  await vi.waitFor(() => expect(s.sent("session/set_config_option")).toHaveLength(2));
  expect(s.sent("session/set_config_option").map((m) => m.params)).toEqual([
    { sessionId: "alpha-1", configId: "speed", value: "fast" },
    { sessionId: "alpha-1", configId: "verbose", type: "boolean", value: true },
  ]);

  await expect(s.session.setConfig?.("speed", "fake-unknown")).rejects.toThrow(TEXT.noSuchOption);
  await expect(s.session.setConfig?.("fake-none", "fast")).rejects.toThrow(TEXT.noSuchOption);
  await expect(s.session.setConfig?.("slider", "3")).rejects.toThrow(TEXT.noSuchOption);
  await new Promise((r) => setTimeout(r, 100));
  expect(s.sent("session/set_config_option")).toHaveLength(2);
});

const values = (from: number, to: number) =>
  Array.from({ length: to - from + 1 }, (_, i) => ({
    value: `fake-v${from + i}`,
    name: `Value ${from + i}`,
  }));

test("option_lists_are_capped", async () => {
  const grouped = {
    id: "big",
    name: "Big",
    type: "select",
    currentValue: "fake-v1",
    options: [
      { group: "g1", name: "Group one", options: values(1, 150) },
      { group: "g2", name: "Group two", options: values(151, 260) },
    ],
  };
  const s = await open(withSession({ configOptions: [grouped] }));
  const [event] = await s.waitKind("configOptions");
  const options = event?.options as { values: Dict[] }[];
  expect(options).toHaveLength(1);
  expect(options[0]?.values).toEqual(
    values(1, MAX_OPTION_VALUES).map((v) => ({ ...v, description: null })),
  );
});

const MODE_OPTION = {
  id: "fake-mode",
  name: "Mode",
  type: "select",
  category: "mode",
  currentValue: "plan",
  options: [
    { value: "plan", name: "Plan", description: "Plans first" },
    { value: "build", name: "Build" },
  ],
};
const OPTION_MODES = [
  { id: "plan", name: "Plan", description: "Plans first" },
  { id: "build", name: "Build", description: null },
];

test("modes_from_a_mode_option", async () => {
  const s = await open(withSession({ configOptions: [MODE_OPTION, VERBOSE] }));
  const [modes] = await s.waitKind("agentModes");
  expect(modes).toEqual({
    kind: "agentModes",
    current: "plan",
    modes: OPTION_MODES,
    configId: "fake-mode",
  });
  await s.session.setAgentMode?.("build");
  await vi.waitFor(() => expect(s.sent("session/set_config_option")).toHaveLength(1));
  expect(s.sent("session/set_config_option")[0]?.params).toEqual({
    sessionId: "alpha-1",
    configId: "fake-mode",
    value: "build",
  });
  await s.waitKind("modeChanged");
  expect(s.sent("session/set_mode")).toEqual([]);
  await expect(s.session.setAgentMode?.("fake-missing")).rejects.toThrow(TEXT.noSuchMode);
  expect(s.sent("session/set_config_option")).toHaveLength(1);

  const both = await open({
    session: { ...SESSION.session, configOptions: [MODE_OPTION, VERBOSE] },
  });
  const [own] = await both.waitKind("agentModes");
  expect(own).toEqual({ kind: "agentModes", current: "ask", modes: ASK_MODES, configId: null });
  const [listed] = await both.waitKind("configOptions");
  const ids = ((listed?.options ?? []) as { id: string }[]).map((o) => o.id);
  expect(ids).toContain("fake-mode");
  await new Promise((r) => setTimeout(r, 200));
  for (const e of both.ofKind("agentModes")) expect(e.configId).toBeNull();
});

const RUN_CALL = { toolCallId: "t-run", title: "ls /tmp/alpha", kind: "execute" };
const opt = (optionId: string, kind: string, name = `Fake ${optionId}`) => ({
  optionId,
  name,
  kind,
});
const ask = (options: unknown[]) => ({
  request: { method: "session/request_permission", params: { toolCall: RUN_CALL, options } },
});
const chars = (n: number, c = "x") => c.repeat(n);
const outcomes = (s: Awaited<ReturnType<typeof open>>) =>
  s.answers().map((m) => (m.result as Dict | undefined)?.outcome);
const answerAll = async (s: Awaited<ReturnType<typeof open>>, decisions: Decision[]) => {
  await s.session.prompt("go");
  for (const [i, decision] of decisions.entries()) {
    const list = await s.waitKind("permissionRequest", i + 1);
    s.decide(list[i], decision);
  }
  await s.waitKind("turnEnd");
};
const modeList = (n: number) =>
  Array.from({ length: n }, (_, i) => ({ id: `m-${i}`, name: `Mode ${i}`, description: `D ${i}` }));
const modesOf = async (availableModes: Dict[]) => {
  const s = await open(
    withSession({ modes: { currentModeId: availableModes[0]?.id, availableModes } }),
  );
  return (await s.waitKind("agentModes"))[0]?.modes as Dict[];
};
const optionsOf = async (configOptions: Dict[]) => {
  const s = await open(withSession({ configOptions }));
  return (await s.waitKind("configOptions"))[0]?.options as Dict[];
};
const flag = (id: string, extra: Dict = {}) => ({
  id,
  name: `Flag ${id}`,
  type: "boolean",
  currentValue: false,
  ...extra,
});
const pick = (value: string, extra: Dict = {}) => ({ value, name: `Value ${value}`, ...extra });
const select = (id: string, options: Dict[]) => ({
  id,
  name: `Select ${id}`,
  type: "select",
  currentValue: options[0]?.value,
  options,
});

describe("request_and_option_caps_hold_at_n_and_n_plus_one", () => {
  test("MAX_PERMISSION_OPTIONS", async () => {
    const rejects = (n: number) =>
      Array.from({ length: n }, (_, i) => opt(`r-${i}`, "reject_once"));
    const atN = [
      opt("first-once", "allow_once"),
      ...rejects(MAX_PERMISSION_OPTIONS - 2),
      opt("last-always", "allow_always"),
    ];
    const pastN = [
      opt("first-once", "allow_once"),
      ...rejects(MAX_PERMISSION_OPTIONS - 1),
      opt("past-always", "allow_always"),
    ];
    expect([atN.length, pastN.length]).toEqual([
      MAX_PERMISSION_OPTIONS,
      MAX_PERMISSION_OPTIONS + 1,
    ]);
    const s = await open({ turn: [ask(atN), ask(pastN)] });
    await answerAll(s, ["allowAlways", "allowAlways"]);
    expect(s.ofKind("permissionRequest").map((e) => e.canAllowAlways)).toEqual([true, false]);
    expect(outcomes(s)).toEqual([
      { outcome: "selected", optionId: "last-always" },
      { outcome: "selected", optionId: "first-once" },
    ]);
  });

  test("MAX_PERMISSION_OPTION_NAME_CHARS", async () => {
    const n = MAX_PERMISSION_OPTION_NAME_CHARS;
    const options = [
      opt("at-n", "allow_once", chars(n)),
      opt("past-n", "allow_always", chars(n + 1)),
      opt("far-past", "reject_once", chars(n * 1_000)),
    ];
    const s = await open({ turn: [ask(options), ask(options), ask(options)] });
    await answerAll(s, ["allowOnce", "allowAlways", "deny"]);
    const cards = s.ofKind("permissionRequest");
    expect(cards.map((e) => e.canAllowAlways)).toEqual([true, true, true]);
    for (const card of cards) expect(JSON.stringify(card)).not.toContain(chars(n + 1));
    expect(outcomes(s)).toEqual([
      { outcome: "selected", optionId: "at-n" },
      { outcome: "selected", optionId: "past-n" },
      { outcome: "selected", optionId: "far-past" },
    ]);
  });

  test("MAX_MODES", async () => {
    expect(await modesOf(modeList(MAX_MODES))).toEqual(modeList(MAX_MODES));
    expect(await modesOf(modeList(MAX_MODES + 1))).toEqual(modeList(MAX_MODES));
  });

  test("MAX_MODE_ID_CHARS", async () => {
    const atN = chars(MAX_MODE_ID_CHARS, "a");
    const modes = await modesOf([
      { id: atN, name: "At" },
      { id: chars(MAX_MODE_ID_CHARS + 1, "b"), name: "Past" },
      { id: "", name: "Empty" },
    ]);
    expect(modes).toEqual([{ id: atN, name: "At", description: null }]);
  });

  test("MAX_MODE_NAME_CHARS", async () => {
    const n = MAX_MODE_NAME_CHARS;
    const modes = await modesOf([
      { id: "at", name: chars(n) },
      { id: "past", name: chars(n + 1) },
    ]);
    expect(modes.map((m) => m.name)).toEqual([chars(n), chars(n)]);
  });

  test("MAX_MODE_DESCRIPTION_CHARS", async () => {
    const n = MAX_MODE_DESCRIPTION_CHARS;
    const modes = await modesOf([
      { id: "at", name: "At", description: chars(n) },
      { id: "past", name: "Past", description: chars(n + 1) },
    ]);
    expect(modes.map((m) => m.description)).toEqual([chars(n), chars(n)]);
  });

  test("MAX_OPTIONS", async () => {
    const flags = (n: number) => Array.from({ length: n }, (_, i) => flag(`f-${i}`));
    const s = await open(
      withSession(
        { configOptions: flags(MAX_OPTIONS) },
        turnOf({ sessionUpdate: "config_option_update", configOptions: flags(MAX_OPTIONS + 1) }),
      ),
    );
    const ids = (e: Ev | undefined) => ((e?.options ?? []) as Dict[]).map((o) => o.id);
    const expected = flags(MAX_OPTIONS).map((f) => f.id);
    expect(ids((await s.waitKind("configOptions"))[0])).toEqual(expected);
    await s.session.prompt("go");
    await s.waitKind("turnEnd");
    await s.waitKind("configOptions", 2);
    expect(ids(s.ofKind("configOptions").at(-1))).toEqual(expected);
  });

  test("MAX_OPTION_VALUES", async () => {
    const options = await optionsOf([
      select("at", values(1, MAX_OPTION_VALUES)),
      select("past", values(1, MAX_OPTION_VALUES + 1)),
    ]);
    const kept = values(1, MAX_OPTION_VALUES).map((v) => ({ ...v, description: null }));
    expect(options.map((o) => o.values)).toEqual([kept, kept]);
  });

  test("MAX_OPTION_ID_CHARS", async () => {
    const atN = chars(MAX_OPTION_ID_CHARS, "a");
    const options = await optionsOf([
      flag(atN),
      flag(chars(MAX_OPTION_ID_CHARS + 1, "b")),
      flag(""),
    ]);
    expect(options.map((o) => o.id)).toEqual([atN]);
  });

  test("MAX_OPTION_VALUE_CHARS", async () => {
    const atN = chars(MAX_OPTION_VALUE_CHARS, "a");
    const options = await optionsOf([
      select("s", [pick(atN), pick(chars(MAX_OPTION_VALUE_CHARS + 1, "b")), pick(""), pick("ok")]),
    ]);
    expect(((options[0]?.values ?? []) as Dict[]).map((v) => v.value)).toEqual([atN, "ok"]);
  });

  test("MAX_OPTION_NAME_CHARS", async () => {
    const n = MAX_OPTION_NAME_CHARS;
    const options = await optionsOf([
      flag("at", { name: chars(n) }),
      flag("past", { name: chars(n + 1) }),
      select("s", [pick("v-at", { name: chars(n) }), pick("v-past", { name: chars(n + 1) })]),
    ]);
    expect(options.map((o) => o.name)).toEqual([chars(n), chars(n), "Select s"]);
    expect(((options[2]?.values ?? []) as Dict[]).map((v) => v.name)).toEqual([chars(n), chars(n)]);
  });

  test("MAX_OPTION_DESCRIPTION_CHARS", async () => {
    const n = MAX_OPTION_DESCRIPTION_CHARS;
    const options = await optionsOf([
      flag("at", { description: chars(n) }),
      flag("past", { description: chars(n + 1) }),
      select("s", [
        pick("v-at", { description: chars(n) }),
        pick("v-past", { description: chars(n + 1) }),
      ]),
    ]);
    expect(options.map((o) => o.description)).toEqual([chars(n), chars(n), null]);
    expect(((options[2]?.values ?? []) as Dict[]).map((v) => v.description)).toEqual([
      chars(n),
      chars(n),
    ]);
  });

  test("MAX_AUTH_METHODS", async () => {
    const methods = (count: number) =>
      Array.from({ length: count }, (_, i) => ({ id: `fake-m${i}`, name: `Method ${i}` }));
    for (const count of [MAX_AUTH_METHODS, MAX_AUTH_METHODS + 1]) {
      const s = await open({
        authRequired: true,
        initialize: {
          protocolVersion: 1,
          agentCapabilities: { loadSession: true },
          authMethods: methods(count),
          agentInfo: { name: "fake-agent", version: "0.0.1" },
        },
      });
      const [card] = await s.waitKind("authRequired");
      expect(card?.methods).toEqual(decodeAuthMethods(methods(count)));
      expect(card?.methods).toEqual(decodeAuthMethods(methods(MAX_AUTH_METHODS)));
      expect(card?.methods).toHaveLength(MAX_AUTH_METHODS);
    }
  });
});
