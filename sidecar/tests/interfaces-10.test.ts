import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterAll, expect, test } from "vitest";
import { decodeAuthMethods } from "../src/acp/decode-common.js";
import { agentEnv } from "../src/acp/limits.js";
import { describe } from "../src/acp/list.js";
import { createClaudeBackend } from "../src/claude/backend.js";
import { childEnv, NESTED_SESSION_VARS } from "../src/claude/env.js";
import type { StartParams } from "../src/protocol.js";

const FAKE = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));
const dir = mkdtempSync(join(tmpdir(), "peroun-interfaces-10-"));
afterAll(() => rmSync(dir, { recursive: true, force: true }));

test("auth_fields_default", () => {
  const methods = decodeAuthMethods([
    { id: "fake-a", name: "Fake A", description: "Fake page" },
    { id: "fake-b" },
    { id: "fake-t", name: "Fake terminal", type: "terminal" },
  ]);
  expect(methods).toHaveLength(3);
  for (const method of methods) {
    expect(method.args, method.id).toEqual([]);
    expect(method.env, method.id).toEqual({});
  }
  expect(methods.map((m) => m.terminal)).toEqual([false, false, true]);
});

const capture = () => {
  let options: Record<string, unknown> = {};
  const queryFn = ({ options: o }: { prompt: AsyncIterable<unknown>; options: object }) => {
    options = o as Record<string, unknown>;
    return {
      [Symbol.asyncIterator]: () => ({ next: () => new Promise<never>(() => {}) }),
      interrupt: async () => {},
      setPermissionMode: async () => {},
      close: () => {},
    };
  };
  return { queryFn, env: () => options.env as Record<string, string | undefined> };
};

const claudeEnv = async (extra: Record<string, unknown> = {}) => {
  const cap = capture();
  const backend = createClaudeBackend(cap.queryFn as never, async () => "2.1.355");
  const params = { sessionKey: "k-fake", cwd: dir, claudePath: "/bin/claude", ...extra };
  const s = await backend.start(params as StartParams, () => {});
  const env = cap.env();
  s.close();
  return env;
};

test("agents_from_the_sidecar_carry_the_session_marker", async () => {
  expect(agentEnv({ HOME: "/fake-home" }).PEROUN_SESSION).toBe("1");
  expect(agentEnv({ HOME: "/fake-home", PEROUN_SESSION: "0" }).PEROUN_SESSION).toBe("1");

  const log = join(dir, "describe.log");
  const file = join(dir, "describe.json");
  writeFileSync(file, JSON.stringify({ log, logEnv: true }));
  const agent = { program: process.execPath, args: [FAKE, file], name: "fake-agent" };
  await describe(agent as never, dir, { env: { ...process.env } });
  const first = readFileSync(log, "utf8").split("\n")[0] as string;
  const acp = JSON.parse(first).env as Record<string, string>;
  expect(acp.PEROUN_SESSION, "the protocol backend's agent").toBe("1");

  expect((await claudeEnv()).PEROUN_SESSION, "the claude backend's agent").toBe("1");
});

test("config_dir_reaches_the_claude_backend", async () => {
  const folder = join(dir, "accounts", "acct-fake-1");
  expect((await claudeEnv({ configDir: folder })).CLAUDE_CONFIG_DIR).toBe(folder);
});

test("children_of_the_sidecar_never_inherit_the_tab_id", () => {
  expect(NESTED_SESSION_VARS).toContain("PEROUN_TERMINAL_TAB");
  for (const profile of [false, true]) {
    const env = childEnv(
      { profile, blanked: new Set() },
      { PEROUN_TERMINAL_TAB: "pty-fake-1", PATH: "/bin" },
    );
    expect(env, `profile ${profile}`).not.toHaveProperty("PEROUN_TERMINAL_TAB");
    expect(env.PATH).toBe("/bin");
  }
});
