import { expect, test } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { ReadSettings } from "../src/claude/settings.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

const rows = [
  { value: "sample-model-a", levels: ["low", "medium", "high"] },
  { value: "sample-model-b", levels: ["low"] },
].map(({ value, levels }) => ({
  value,
  displayName: value,
  description: "",
  supportedEffortLevels: levels,
}));

// The agent lists its models once the gate opens and never answers a model pick.
let openGate: () => void = () => {};
const gate = new Promise<void>((resolve) => {
  openGate = resolve;
});
const queryFn = () => ({
  [Symbol.asyncIterator]: () => ({
    next: () => new Promise<IteratorResult<unknown>>(() => {}),
    return: async () => ({ value: undefined, done: true as const }),
  }),
  interrupt: async () => {},
  close: () => {},
  setModel: () => new Promise<void>(() => {}),
  applyFlagSettings: async () => {},
  setPermissionMode: async () => {},
  supportedModels: () => gate.then(() => rows),
});

const params: StartParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/opt/fake-agent/x" };
const read: ReadSettings = async () => ({ model: "sample-model-a", effort: "high", mode: null });

test("a_pending_model_lists_the_level_it_can_run", async () => {
  const events: AgentEvent[] = [];
  const session = await createClaudeBackend(
    queryFn as never,
    async () => "2.1.400",
    read,
    {},
    "darwin",
  ).start(params, (e) => events.push(e));
  const pick = (session as unknown as { setModel: (m: string) => Promise<unknown> }).setModel(
    "sample-model-b",
  );
  expect(await pick).toEqual({ queued: true });
  openGate();
  const lists = () =>
    events.filter((e) => e.kind === "models") as unknown as { current: string; effort: unknown }[];
  for (let i = 0; i < 50 && lists().length === 0; i++) await new Promise((r) => setTimeout(r, 1));
  expect(lists().length).toBeGreaterThan(0);
  expect(lists().at(-1)).toMatchObject({ current: "sample-model-b", effort: "low" });
});
