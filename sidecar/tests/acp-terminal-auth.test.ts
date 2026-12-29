import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, expect, test } from "vitest";
import { decodeAuthMethods, decodeCapabilities } from "../src/acp/decode-common.js";
import { MAX_AUTH_ARG_CHARS, MAX_AUTH_ARGS, MAX_AUTH_ENV } from "../src/acp/limits.js";
import { describe as describeAgent } from "../src/acp/list.js";

type Dict = Record<string, unknown>;

const FAKE_AGENT = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));
const FIXTURE = JSON.parse(
  readFileSync(
    fileURLToPath(new URL("../../fixtures/release-1-1/account.json", import.meta.url)),
    "utf8",
  ),
) as { authMethods: Dict[]; initializeResponseAgentCapabilities: Dict };

const SAMPLE_AGENT = {
  id: "sample-agent-login",
  name: "Sample sign-in",
  description: "Signs in through the sample service.",
  terminal: false,
  args: [],
  env: {},
};
const SAMPLE_TERMINAL = {
  id: "sample-terminal-login",
  name: "Sign in in a terminal",
  description: null,
  terminal: true,
  args: ["--sample-login"],
  env: { SAMPLE_LOGIN_MODE: "terminal" },
};

let dir = "";

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "peroun-acp-terminal-auth-"));
});

afterEach(() => {
  rmSync(dir, { recursive: true, force: true });
});

const terminal = (id: string, extra: Dict) => ({
  id,
  name: `Fake ${id}`,
  type: "terminal",
  ...extra,
});

test("terminal_methods_keep_args_and_env", { timeout: 30_000 }, async () => {
  expect(decodeAuthMethods(FIXTURE.authMethods)).toEqual([SAMPLE_AGENT, SAMPLE_TERMINAL]);

  const [bare] = decodeAuthMethods([terminal("fake-bare", {})]);
  expect(bare).toEqual({
    id: "fake-bare",
    name: "Fake fake-bare",
    description: null,
    terminal: true,
    args: [],
    env: {},
  });

  const [many] = decodeAuthMethods([
    terminal("fake-many", {
      args: ["--fake-login", "two words", ""],
      env: { FAKE_LOGIN_A: "alpha", FAKE_LOGIN_B: "" },
    }),
  ]);
  expect(many?.args).toEqual(["--fake-login", "two words", ""]);
  expect(many?.env).toEqual({ FAKE_LOGIN_A: "alpha", FAKE_LOGIN_B: "" });

  expect(decodeCapabilities(FIXTURE.initializeResponseAgentCapabilities)).toMatchObject({
    authStatus: true,
    logout: true,
  });
  expect(decodeCapabilities({ auth: { status: {} } })).toMatchObject({
    authStatus: true,
    logout: false,
  });
  expect(decodeCapabilities({ auth: { logout: {} } })).toMatchObject({
    authStatus: false,
    logout: true,
  });
  expect(decodeCapabilities({ loadSession: true })).toMatchObject({
    authStatus: false,
    logout: false,
  });

  const scenario = join(dir, "scenario.json");
  writeFileSync(
    scenario,
    JSON.stringify({
      initialize: {
        protocolVersion: 1,
        agentCapabilities: { ...FIXTURE.initializeResponseAgentCapabilities },
        authMethods: FIXTURE.authMethods,
        agentInfo: { name: "fake-agent", version: "0.0.1" },
      },
    }),
  );
  const described = await describeAgent(
    { program: process.execPath, args: [FAKE_AGENT, scenario], name: "fake-agent" },
    dir,
  );
  expect(described.authMethods).toEqual([SAMPLE_AGENT, SAMPLE_TERMINAL]);
  expect(described.authStatus).toBe(true);
  expect(described.logout).toBe(true);
});

test("terminal_method_args_are_capped", () => {
  expect([MAX_AUTH_ARGS, MAX_AUTH_ARG_CHARS, MAX_AUTH_ENV]).toEqual([32, 4_096, 64]);

  const args = (n: number) => Array.from({ length: n }, (_, i) => `--fake-${i}`);
  const env = (n: number) =>
    Object.fromEntries(Array.from({ length: n }, (_, i) => [`FAKE_LOGIN_${i}`, `v${i}`]));
  const longest = "a".repeat(MAX_AUTH_ARG_CHARS);

  const decoded = decodeAuthMethods([
    terminal("fake-args-32", { args: args(MAX_AUTH_ARGS) }),
    terminal("fake-args-33", { args: args(MAX_AUTH_ARGS + 1) }),
    terminal("fake-chars-4096", { args: ["--fake", longest] }),
    terminal("fake-chars-4097", { args: ["--fake", `${longest}a`] }),
    terminal("fake-env-64", { env: env(MAX_AUTH_ENV) }),
    terminal("fake-env-65", { env: env(MAX_AUTH_ENV + 1) }),
  ]);
  expect(decoded.map((m) => m.id)).toEqual(["fake-args-32", "fake-chars-4096", "fake-env-64"]);
  expect(decoded[0]?.args).toEqual(args(MAX_AUTH_ARGS));
  expect(decoded[1]?.args).toEqual(["--fake", longest]);
  expect(decoded[2]?.env).toEqual(env(MAX_AUTH_ENV));
});
