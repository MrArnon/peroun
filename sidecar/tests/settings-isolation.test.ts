import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentBackend } from "../src/backend.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

const sdk = vi.hoisted(() => {
  const fakeQuery = () => ({
    [Symbol.asyncIterator]: () => ({ next: () => new Promise(() => {}) }),
    interrupt: async () => {},
    setPermissionMode: async () => {},
    supportedModels: async () => [{ value: "default", displayName: "Default", description: "" }],
    close: () => {},
  });
  return {
    query: vi.fn(fakeQuery),
    resolveSettings: vi.fn(async () => ({ effective: {} })),
    filterEscalatingDefaultMode: vi.fn(() => ({ permissions: { defaultMode: "plan" } })),
  };
});

vi.mock("@anthropic-ai/claude-agent-sdk", () => sdk);

const stdio = vi.hoisted(() => ({ runStdio: vi.fn(async () => {}) }));

vi.mock("../src/stdio.js", () => stdio);

const { createClaudeBackend } = await import("../src/claude/backend.js");

const params: StartParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/x" };

afterEach(() => {
  vi.unstubAllEnvs();
});

beforeEach(() => {
  sdk.query.mockClear();
  sdk.resolveSettings.mockClear();
});

test("an_injected_agent_never_reads_the_real_settings_files", async () => {
  const fake = vi.fn((...args: unknown[]) => sdk.query(...(args as [])));
  const events: AgentEvent[] = [];
  await createClaudeBackend(fake as never).start(params, (e) => events.push(e));
  await new Promise((r) => setTimeout(r, 20));
  expect(fake).toHaveBeenCalledTimes(1);
  expect(fake).not.toBe(sdk.query);
  expect(sdk.resolveSettings).not.toHaveBeenCalled();
  expect(events.some((e) => e.kind === "settingsMode")).toBe(false);
});

test("the_entry_point_reads_the_settings_files_and_the_model_variable", async () => {
  vi.stubEnv("ANTHROPIC_MODEL", "m-env-test");
  await import("../src/main.js");
  expect(stdio.runStdio).toHaveBeenCalledTimes(1);
  const backend = stdio.runStdio.mock.calls[0]?.[2] as AgentBackend;
  const events: AgentEvent[] = [];
  await backend.start(params, (e) => events.push(e));
  await vi.waitFor(() => expect(events).toContainEqual({ kind: "settingsMode", mode: "plan" }));
  expect(sdk.resolveSettings).toHaveBeenCalledWith(
    expect.objectContaining({ cwd: "/tmp/work", settingSources: ["user", "project", "local"] }),
  );
  await vi.waitFor(() =>
    expect(events).toContainEqual(
      expect.objectContaining({ kind: "models", current: "m-env-test" }),
    ),
  );
});
