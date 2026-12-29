import { expect, test, vi } from "vitest";
import type { AgentSession } from "../src/backend.js";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { ReadSettings, SettingsSnapshot } from "../src/claude/settings.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;
type Answer = "ok" | "reject";

const rows = ["sample-model-a", "sample-model-b"].map((value) => ({
  value,
  displayName: value,
  description: "",
  supportedEffortLevels: ["low", "high"],
}));

// An agent that answers nothing until its start hooks end; each control call takes the next
// scripted answer for its name.
const makeAgent = (script: Partial<Record<string, Answer[]>> = {}) => {
  const userTexts: string[] = [];
  const log: string[] = [];
  let hooksDone = false;
  const waiting: (() => void)[] = [];
  let openGate: () => void = () => {};
  const gate = new Promise<void>((r) => {
    openGate = r;
  });
  const afterHooks = (f: () => void) => (hooksDone ? f() : waiting.push(f));
  const control = (name: string, arg: unknown) => {
    log.push(`ask ${name} ${typeof arg === "string" ? arg : JSON.stringify(arg)}`);
    const answer = script[name]?.shift() ?? "ok";
    return new Promise<void>((resolve, reject) =>
      afterHooks(() =>
        setTimeout(() => {
          log.push(`${answer} ${name}`);
          if (answer === "reject") reject(new Error(`fake ${name} refusal`));
          else resolve();
        }, 5),
      ),
    );
  };
  const queryFn = ({ prompt }: { prompt: AsyncIterable<unknown> }) => {
    void (async () => {
      for await (const m of prompt) {
        const content = ((m as Dict).message as { content: unknown }).content;
        const text = Array.isArray(content)
          ? (content as { text?: string }[]).map((b) => b.text ?? "").join("")
          : String(content);
        userTexts.push(text);
      }
    })().catch(() => {});
    return {
      [Symbol.asyncIterator]: () => ({
        next: () => new Promise<IteratorResult<unknown>>(() => {}),
        return: async () => ({ value: undefined, done: true as const }),
      }),
      interrupt: async () => {},
      close: () => {},
      setModel: (m: string) => control("setModel", m),
      applyFlagSettings: (s: unknown) => control("applyFlagSettings", s),
      setPermissionMode: (m: string) => control("setPermissionMode", m),
      supportedModels: () => gate.then(() => rows),
    };
  };
  const hookEnd = () => {
    hooksDone = true;
    for (const f of waiting.splice(0)) f();
    openGate();
  };
  return { queryFn, userTexts, log, hookEnd };
};

const params: StartParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/opt/fake-agent/x" };

const filesSay =
  (mode: string | null): ReadSettings =>
  async () =>
    ({ model: null, effort: null, mode }) as SettingsSnapshot;

const open = async (agent: ReturnType<typeof makeAgent>, read: ReadSettings) => {
  const events: AgentEvent[] = [];
  const session: AgentSession = await createClaudeBackend(
    agent.queryFn as never,
    async () => "2.1.400",
    read,
    {},
    "darwin",
  ).start(params, (e) => events.push(e));
  return { session, events };
};

const kinds = (events: AgentEvent[], wanted: string[]) =>
  (events as unknown as Dict[]).filter((e) => wanted.includes(e.kind as string));

const setModel = (s: AgentSession, model: string) =>
  (s as unknown as { setModel: (m: string) => Promise<unknown> }).setModel(model);

const settle = () => new Promise((r) => setTimeout(r, 40));

test("a_failed_pending_mode_shows_the_mode_the_settings_name", async () => {
  const agent = makeAgent({ setPermissionMode: ["reject"] });
  const { session, events } = await open(agent, filesSay("acceptEdits"));
  await session.setMode("plan" as never);
  await session.prompt("held");
  await settle();
  agent.hookEnd();
  await vi.waitFor(() => expect(kinds(events, ["promptsReturned"])).toHaveLength(1));
  const tail = kinds(events, ["notice", "modeChanged", "optionsQueued", "settingsMode"]);
  expect(tail.slice(-2)).toEqual([
    {
      kind: "notice",
      text: "Could not set the mode: fake setPermissionMode refusal; your message was not sent",
    },
    { kind: "modeChanged", mode: "acceptEdits" },
  ]);
});

test("a_failed_pending_mode_with_no_known_mode_clears_the_pick", async () => {
  const agent = makeAgent({ setPermissionMode: ["reject"] });
  let answer: (s: SettingsSnapshot) => void = () => {};
  const late: ReadSettings = () =>
    new Promise<SettingsSnapshot>((r) => {
      answer = r;
    });
  const { session, events } = await open(agent, late);
  await session.setMode("plan" as never);
  agent.hookEnd();
  await vi.waitFor(() =>
    expect(kinds(events, ["notice"])).toEqual([
      { kind: "notice", text: "Could not set the mode: fake setPermissionMode refusal" },
    ]),
  );
  const after = (events as unknown as Dict[]).slice(
    (events as unknown as Dict[]).findIndex((e) => e.kind === "notice"),
  );
  expect(after).toContainEqual({ kind: "optionsQueued" });
  expect(kinds(events, ["modeChanged"])).toEqual([]);

  answer({ model: null, effort: null, mode: "acceptEdits" });
  await vi.waitFor(() =>
    expect(kinds(events, ["settingsMode"])).toEqual([
      { kind: "settingsMode", mode: "acceptEdits" },
    ]),
  );
});

test("a_later_mode_pick_that_applies_sends_the_held_message", async () => {
  const agent = makeAgent({ setPermissionMode: ["reject", "ok"] });
  const { session, events } = await open(agent, filesSay(null));
  await session.setMode("plan" as never);
  await session.prompt("held");
  agent.hookEnd();
  await new Promise((r) => setTimeout(r, 0));
  expect(agent.log).toEqual(["ask setPermissionMode plan"]);
  await session.setMode("acceptEdits" as never);
  await vi.waitFor(() => expect(agent.userTexts).toEqual(["held"]));
  expect(kinds(events, ["promptsReturned"])).toEqual([]);
  expect(
    kinds(events, ["notice"]).filter((n) => String(n.text).startsWith("Could not set the mode")),
  ).toEqual([]);
  expect(kinds(events, ["modeChanged"])).toEqual([{ kind: "modeChanged", mode: "acceptEdits" }]);
});

test("the_first_model_list_shows_a_queued_model_pick", async () => {
  const applied = makeAgent();
  const ok = await open(applied, filesSay(null));
  expect(await setModel(ok.session, "sample-model-b")).toEqual({ queued: true });
  applied.hookEnd();
  await vi.waitFor(() => expect(applied.log).toContain("ok setModel"));
  await settle();
  const lists = kinds(ok.events, ["models"]);
  expect(lists.length).toBeGreaterThan(0);
  expect(lists.map((l) => l.current)).toEqual(lists.map(() => "sample-model-b"));

  const refused = makeAgent({ setModel: ["reject"] });
  const no = await open(refused, filesSay(null));
  await setModel(no.session, "sample-model-b");
  refused.hookEnd();
  await vi.waitFor(() => expect(refused.log).toContain("reject setModel"));
  await settle();
  const seen = kinds(no.events, ["models", "notice"]).map((e) => e.kind);
  expect(seen).toEqual(["models", "notice", "models"]);
  expect(kinds(no.events, ["models"])[0]?.current).toBe("sample-model-b");
  expect(kinds(no.events, ["models"]).at(-1)?.current).not.toBe("sample-model-b");
});
