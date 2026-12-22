import { expect, test } from "vitest";
import { childEnv, NESTED_SESSION_VARS } from "../src/claude/env.js";

const source = {
  CLAUDECODE: "1",
  CLAUDE_CODE_ENTRYPOINT: "cli",
  CLAUDE_CODE_SSE_PORT: "1234",
  CLAUDE_CODE_SESSION_ID: "parent",
  CLAUDE_PID: "42",
  AI_AGENT: "x",
  CLAUDE_CODE_USE_BEDROCK: "1",
  CLAUDE_CODE_OAUTH_TOKEN: "dummy-token",
  CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC: "1",
  ANTHROPIC_MODEL: "m",
  CLAUDE_CONFIG_DIR: "/tmp/dummy-config",
  PATH: "/bin",
};

test("inherit_drops_only_nested_session_markers", () => {
  const env = childEnv({ profile: false, blanked: new Set() }, source);
  for (const name of ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CLAUDE_CODE_SSE_PORT"]) {
    expect(env).not.toHaveProperty(name);
  }
  expect(env).not.toHaveProperty("CLAUDE_CODE_SESSION_ID");
  expect(env).not.toHaveProperty("CLAUDE_PID");
  expect(env).not.toHaveProperty("AI_AGENT");
  expect(env.CLAUDE_CODE_USE_BEDROCK).toBe("1");
  expect(env.CLAUDE_CODE_OAUTH_TOKEN).toBe("dummy-token");
  expect(env.CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC).toBe("1");
  expect(env.ANTHROPIC_MODEL).toBe("m");
  expect(env.CLAUDE_CONFIG_DIR).toBe("/tmp/dummy-config");
});

test("markers_match_case_insensitively", () => {
  const env = childEnv(
    { profile: false, blanked: new Set() },
    { claudecode: "1", Claude_Pid: "1" },
  );
  expect(Object.keys(env)).toEqual([]);
});

test("inherit_adds_the_host_login_shell_vars", () => {
  const env = childEnv(
    {
      profile: false,
      blanked: new Set(),
      extra: { ANTHROPIC_BASE_URL: "https://shell.example.test" },
    },
    source,
  );
  expect(env.ANTHROPIC_BASE_URL).toBe("https://shell.example.test");
});

test("profile_drops_markers_and_user_agent_vars", () => {
  const env = childEnv({ profile: true, blanked: new Set() }, source);
  for (const name of [...NESTED_SESSION_VARS, "CLAUDE_CODE_USE_BEDROCK", "ANTHROPIC_MODEL"]) {
    expect(env).not.toHaveProperty(name);
  }
  expect(env.CLAUDE_CONFIG_DIR).toBe("/tmp/dummy-config");
  expect(env.PATH).toBe("/bin");
});
