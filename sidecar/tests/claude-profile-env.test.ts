import { expect, test } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { createMockBackend } from "../src/mock-backend.js";
import type { StartParams } from "../src/protocol.js";
import { createServer } from "../src/server.js";

function capture() {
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
  return {
    queryFn,
    options: () => options,
    env: () => options.env as Record<string, string | undefined>,
  };
}

const params = (extra: Partial<StartParams>): StartParams => ({
  sessionKey: "k",
  cwd: "/tmp",
  claudePath: "/bin/claude",
  ...extra,
});

async function envFor(extra: Partial<StartParams>) {
  const saved = { ...process.env };
  process.env.ANTHROPIC_API_KEY = "dummy-key";
  process.env.ANTHROPIC_AUTH_TOKEN = "dummy-token";
  process.env.ANTHROPIC_CUSTOM_HEADERS = "x-test: 1";
  process.env.AWS_BEARER_TOKEN_BEDROCK = "dummy-bedrock";
  process.env.ANTHROPIC_BASE_URL = "https://user.example.test";
  process.env.ANTHROPIC_IDENTITY_TOKEN = "dummy-identity";
  process.env.ANTHROPIC_UNIX_SOCKET = "/tmp/dummy.sock";
  process.env.anthropic_profile = "dummy-profile";
  process.env.Claude_Code_Client_Cert = "/tmp/dummy.pem";
  process.env.CLAUDE_CONFIG_DIR = "/tmp/dummy-config";
  try {
    const cap = capture();
    const backend = createClaudeBackend(cap.queryFn as never, async () => "2.1.355");
    const s = await backend.start(params(extra), () => {});
    const env = cap.env();
    s.close();
    return env;
  } finally {
    for (const k of Object.keys(process.env)) if (!(k in saved)) delete process.env[k];
    for (const [k, v] of Object.entries(saved)) process.env[k] = v;
  }
}

const blanked = {
  ANTHROPIC_API_KEY: "",
  ANTHROPIC_AUTH_TOKEN: "",
  ANTHROPIC_CUSTOM_HEADERS: "",
  ANTHROPIC_BASE_URL: "",
  AWS_REGION: "us-east-1",
};

test("strip_auth_env_drops_inherited_credentials", async () => {
  const env = await envFor({ stripAuthEnv: true, settings: { env: blanked } });
  expect(env).not.toHaveProperty("ANTHROPIC_API_KEY");
  expect(env).not.toHaveProperty("ANTHROPIC_AUTH_TOKEN");
  expect(env).not.toHaveProperty("ANTHROPIC_CUSTOM_HEADERS");
  expect(env).not.toHaveProperty("ANTHROPIC_BASE_URL");
});

test("strip_drops_every_agent_prefix_except_the_keep_list", async () => {
  const env = await envFor({ stripAuthEnv: true, settings: { model: "haiku" } });
  for (const name of [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_CUSTOM_HEADERS",
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_IDENTITY_TOKEN",
    "ANTHROPIC_UNIX_SOCKET",
    "anthropic_profile",
    "Claude_Code_Client_Cert",
  ]) {
    expect(env).not.toHaveProperty(name);
  }
  expect(env.CLAUDE_CONFIG_DIR).toBe("/tmp/dummy-config");
  expect(env.AWS_BEARER_TOKEN_BEDROCK).toBe("dummy-bedrock");
});

test("strip_also_drops_blanked_names_outside_the_prefixes", async () => {
  const env = await envFor({
    stripAuthEnv: true,
    settings: { env: { ...blanked, AWS_BEARER_TOKEN_BEDROCK: "" } },
  });
  expect(env).not.toHaveProperty("AWS_BEARER_TOKEN_BEDROCK");
  expect(env.CLAUDE_CONFIG_DIR).toBe("/tmp/dummy-config");
});

test("blanked_names_are_kept_without_the_flag", async () => {
  const env = await envFor({ settings: { env: { ...blanked, AWS_BEARER_TOKEN_BEDROCK: "" } } });
  expect(env.ANTHROPIC_API_KEY).toBe("dummy-key");
  expect(env.ANTHROPIC_IDENTITY_TOKEN).toBe("dummy-identity");
  expect(env.AWS_BEARER_TOKEN_BEDROCK).toBe("dummy-bedrock");
});

test("without_flag_credentials_are_inherited", async () => {
  const env = await envFor({});
  expect(env.ANTHROPIC_API_KEY).toBe("dummy-key");
  expect(env.ANTHROPIC_AUTH_TOKEN).toBe("dummy-token");
});

test("start_rejects_non_boolean_strip_auth_env", async () => {
  const lines: string[] = [];
  const server = createServer(createMockBackend(), (l) => lines.push(l));
  const send = async (id: number, stripAuthEnv: unknown) => {
    await server.handle(
      JSON.stringify({
        jsonrpc: "2.0",
        id,
        method: "session/start",
        params: { sessionKey: `k${id}`, cwd: "/tmp", claudePath: "/bin/claude", stripAuthEnv },
      }),
    );
    return lines.map((l) => JSON.parse(l)).find((m) => m.id === id);
  };
  expect((await send(1, "yes")).error).toBeDefined();
  expect((await send(2, true)).error).toBeUndefined();
});

async function optionsFor(extra: Partial<StartParams>, version: string | null) {
  const cap = capture();
  const backend = createClaudeBackend(cap.queryFn as never, async () => version);
  const s = await backend.start(params(extra), () => {});
  s.close();
  return cap.options();
}

test("settings_are_delivered_off_argv", async () => {
  const o = await optionsFor({ settings: { env: {} } }, "2.1.355 (Claude Code)");
  expect(o.settingsDelivery).toBe("initialize");
  expect(await optionsFor({}, null)).not.toHaveProperty("settingsDelivery");
});

test("unreadable_version_with_settings_still_stays_off_argv", async () => {
  const o = await optionsFor({ settings: { env: {} } }, null);
  expect(o.settingsDelivery).toBe("initialize");
  expect(o.settings).toEqual({ env: {} });
});

test("old_claude_fails_start_instead_of_using_argv", async () => {
  await expect(optionsFor({ settings: { env: {} } }, "2.1.326 (Claude Code)")).rejects.toThrow(
    /too old/,
  );
  await expect(optionsFor({ settings: { env: {} } }, "1.9.0")).rejects.toThrow(/too old/);
  await expect(optionsFor({ settings: { env: {} } }, "2.1.327")).resolves.toBeDefined();
});

async function cloudEnv(extra: Partial<StartParams>) {
  const saved = { ...process.env };
  Object.assign(process.env, {
    ANTHROPIC_BEDROCK_BASE_URL: "https://bedrock.example.test",
    ANTHROPIC_BEDROCK_REGION_PREFIX: "us",
    ANTHROPIC_BEDROCK_SERVICE_TIER: "t",
    ANTHROPIC_BEDROCK_MANTLE_BASE_URL: "https://mantle.example.test",
    ANTHROPIC_SMALL_FAST_MODEL_AWS_REGION: "us-west-2",
    ANTHROPIC_VERTEX_BASE_URL: "https://vertex.example.test",
    ANTHROPIC_VERTEX_REGION_X: "r",
    ANTHROPIC_BASE_URL: "https://user.example.test",
    _CLAUDE_CODE_ASSUME_FIRST_PARTY_BASE_URL: "1",
  });
  try {
    const cap = capture();
    const backend = createClaudeBackend(cap.queryFn as never, async () => "2.1.355");
    const s = await backend.start(params(extra), () => {});
    s.close();
    return cap.env();
  } finally {
    for (const k of Object.keys(process.env)) if (!(k in saved)) delete process.env[k];
    for (const [k, v] of Object.entries(saved)) process.env[k] = v;
  }
}

test("bedrock_keeps_its_own_endpoint_and_region_vars", async () => {
  const env = await cloudEnv({
    stripAuthEnv: true,
    keepEnv: ["ANTHROPIC_BEDROCK_", "ANTHROPIC_SMALL_FAST_MODEL_AWS_REGION"],
    settings: { env: { CLAUDE_CODE_USE_BEDROCK: "1", ANTHROPIC_BEDROCK_MANTLE_BASE_URL: "" } },
  });
  expect(env.ANTHROPIC_BEDROCK_BASE_URL).toBe("https://bedrock.example.test");
  expect(env.ANTHROPIC_BEDROCK_REGION_PREFIX).toBe("us");
  expect(env.ANTHROPIC_BEDROCK_SERVICE_TIER).toBe("t");
  expect(env.ANTHROPIC_SMALL_FAST_MODEL_AWS_REGION).toBe("us-west-2");
  expect(env).not.toHaveProperty("ANTHROPIC_BEDROCK_MANTLE_BASE_URL");
  expect(env).not.toHaveProperty("ANTHROPIC_VERTEX_BASE_URL");
  expect(env).not.toHaveProperty("ANTHROPIC_BASE_URL");
});

test("vertex_keeps_its_own_vars_only", async () => {
  const env = await cloudEnv({
    stripAuthEnv: true,
    keepEnv: ["ANTHROPIC_VERTEX_"],
    settings: { env: { CLAUDE_CODE_USE_VERTEX: "1", ANTHROPIC_VERTEX_REGION_X: "" } },
  });
  expect(env.ANTHROPIC_VERTEX_BASE_URL).toBe("https://vertex.example.test");
  expect(env).not.toHaveProperty("ANTHROPIC_VERTEX_REGION_X");
  expect(env).not.toHaveProperty("ANTHROPIC_BEDROCK_BASE_URL");
  expect(env).not.toHaveProperty("ANTHROPIC_SMALL_FAST_MODEL_AWS_REGION");
});

test("key_helper_kinds_keep_no_cloud_vars", async () => {
  const env = await cloudEnv({ stripAuthEnv: true, keepEnv: [], settings: { env: {} } });
  for (const name of [
    "ANTHROPIC_BEDROCK_BASE_URL",
    "ANTHROPIC_SMALL_FAST_MODEL_AWS_REGION",
    "ANTHROPIC_VERTEX_BASE_URL",
    "_CLAUDE_CODE_ASSUME_FIRST_PARTY_BASE_URL",
  ]) {
    expect(env).not.toHaveProperty(name);
  }
});

test("inherit_keeps_cloud_vars_without_a_keep_list", async () => {
  const env = await cloudEnv({});
  expect(env.ANTHROPIC_BEDROCK_BASE_URL).toBe("https://bedrock.example.test");
  expect(env._CLAUDE_CODE_ASSUME_FIRST_PARTY_BASE_URL).toBe("1");
});

test("start_rejects_a_malformed_keep_list", async () => {
  const lines: string[] = [];
  const server = createServer(createMockBackend(), (l) => lines.push(l));
  const send = async (id: number, keepEnv: unknown) => {
    await server.handle(
      JSON.stringify({
        jsonrpc: "2.0",
        id,
        method: "session/start",
        params: { sessionKey: `k${id}`, cwd: "/tmp", claudePath: "/bin/claude", keepEnv },
      }),
    );
    return lines.map((l) => JSON.parse(l)).find((m) => m.id === id);
  };
  expect((await send(1, "ANTHROPIC_")).error).toBeDefined();
  expect((await send(2, [1])).error).toBeDefined();
  expect((await send(3, ["ANTHROPIC_VERTEX_"])).error).toBeUndefined();
});

test("profile_start_refuses_an_unreadable_version", async () => {
  await expect(optionsFor({ stripAuthEnv: true, settings: { env: {} } }, null)).rejects.toThrow(
    /Could not determine the Claude Code version; connection profiles need 2\.1\.327 or newer/,
  );
  await expect(optionsFor({ stripAuthEnv: true }, null)).rejects.toThrow(/Could not determine/);
  await expect(optionsFor({ stripAuthEnv: true }, "unknown")).rejects.toThrow(
    /Could not determine/,
  );
  await expect(
    optionsFor({ stripAuthEnv: true, settings: { env: {} } }, "2.1.355"),
  ).resolves.toBeDefined();
});

test("inherit_start_with_an_unreadable_version_is_unchanged", async () => {
  await expect(optionsFor({}, null)).resolves.toBeDefined();
  await expect(optionsFor({ settings: { model: "haiku" } }, null)).resolves.toBeDefined();
});
