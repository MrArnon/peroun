import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";
import { isolatedAgentEnv } from "./helpers/isolated-env.js";

type Frame = Record<string, unknown>;

const recorded = JSON.parse(
  readFileSync(
    fileURLToPath(
      new URL("../../fixtures/release-1-1/account/session-not-signed-in.json", import.meta.url),
    ),
    "utf8",
  ),
) as { frames: Frame[] };

const frame = (type: string): Frame => {
  const found = recorded.frames.find((f) => f.type === type);
  if (!found) throw new Error(`no ${type} frame in the fixture`);
  return found;
};

const TEXT = String(frame("assistant").text);

const frames = (error: string): Frame[] => [
  {
    type: "system",
    subtype: "init",
    apiKeySource: frame("system").apiKeySource,
    session_id: "s-fake-1",
    model: "model-fake",
    permissionMode: "default",
    tools: [],
    mcp_servers: [],
    slash_commands: [],
  },
  {
    type: "assistant",
    error,
    message: { role: "assistant", content: [{ type: "text", text: TEXT }] },
    parent_tool_use_id: null,
    session_id: "s-fake-1",
    uuid: "00000000-0000-4000-8000-000000000001",
  },
  {
    type: "result",
    subtype: frame("result").subtype,
    is_error: frame("result").is_error,
    result: frame("result").result,
    session_id: "s-fake-1",
  },
];

const agentRoot = mkdtempSync(join(tmpdir(), "peroun-account-frame-test-"));
afterAll(() => rmSync(agentRoot, { recursive: true, force: true }));

const run = async (error: string, extra: Partial<StartParams>) => {
  const events: AgentEvent[] = [];
  const query = () => {
    const list = frames(error);
    return {
      async *[Symbol.asyncIterator]() {
        yield* list;
      },
      interrupt: async () => {},
      setPermissionMode: async () => {},
      close: () => {},
    };
  };
  const backend = createClaudeBackend(query as never, async () => "2.1.355");
  const params = {
    sessionKey: "k-fake",
    cwd: "/tmp/work-fake",
    claudePath: "/opt/fake/bin/claude",
    env: isolatedAgentEnv(agentRoot),
    ...extra,
  };
  const s = await backend.start(params as StartParams, (e) => events.push(e));
  await vi.waitFor(() => expect(events.some((e) => e.kind === "closed")).toBe(true));
  s.close();
  return events.filter((e) => e.kind === "authRequired") as { account?: string }[];
};

test("a_raw_not_signed_in_frame_reaches_the_account_signal", async () => {
  const signals = await run("authentication_failed", { connection: "acct-fake-1" });
  expect(signals.map((e) => e.account)).toEqual(["acct-fake-1"]);
  const own = await run("authentication_failed", {});
  expect(own.map((e) => e.account)).toEqual(["inherit"]);
});

test("another_error_frame_asks_for_no_sign_in", async () => {
  expect(await run("rate_limit", { connection: "acct-fake-1" })).toEqual([]);
});
