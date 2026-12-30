import { afterEach, expect, test } from "vitest";
import {
  decodeAgentInfo,
  decodeAuthMethods,
  decodeCapabilities,
} from "../src/acp/decode-common.js";
import { agentEnv, clean, cut, cutBytes, maskSecrets } from "../src/acp/limits.js";
import { acquireSlot, runningProcesses, setProcessReporter } from "../src/acp/processes.js";

const held: (() => void)[] = [];

afterEach(() => {
  for (const release of held.splice(0)) release();
  setProcessReporter(null);
});

test("slots_are_shared_and_capped", () => {
  const start = runningProcesses();
  expect(start).toBe(0);
  for (let i = 0; i < 16; i++) {
    const release = acquireSlot();
    expect(release, `slot ${i + 1}`).not.toBeNull();
    if (release) held.push(release);
  }
  expect(runningProcesses()).toBe(16);
  expect(acquireSlot()).toBeNull();
  expect(runningProcesses()).toBe(16);

  const first = held.shift();
  first?.();
  expect(runningProcesses()).toBe(15);
  first?.();
  expect(runningProcesses()).toBe(15);

  const again = acquireSlot();
  expect(again).not.toBeNull();
  if (again) held.push(again);
  expect(runningProcesses()).toBe(16);
  expect(acquireSlot()).toBeNull();

  for (const release of held.splice(0)) {
    release();
    release();
  }
  expect(runningProcesses()).toBe(0);
});

test("common_decoders_cap_their_fields", () => {
  const at = (n: number, c = "n") => c.repeat(n);
  expect(decodeAgentInfo({ name: at(100), version: at(100, "1") })).toEqual({
    name: at(100),
    version: at(100, "1"),
  });
  expect(decodeAgentInfo({ name: at(101), version: at(101, "1") })).toEqual({
    name: at(100),
    version: at(100, "1"),
  });
  expect(decodeAgentInfo({ name: "fake\u0007-agent", version: "1.0\r" })).toEqual({
    name: "fake-agent",
    version: "1.0",
  });
  for (const value of [
    { name: 5, version: { major: 1 } },
    { name: "", version: "" },
    { name: null, version: ["1"] },
    {},
    undefined,
    null,
    "fake-agent",
    [],
  ]) {
    expect(decodeAgentInfo(value), JSON.stringify(value)).toEqual({ name: null, version: null });
  }

  const eleven = Array.from({ length: 11 }, (_, i) => ({ id: `fake-m${i}`, name: `Fake ${i}` }));
  expect(decodeAuthMethods(eleven).map((m) => m.id)).toEqual(eleven.slice(0, 10).map((m) => m.id));
  const ids = decodeAuthMethods([
    { id: "", name: "Empty" },
    { id: at(65, "i"), name: "Too long" },
    { id: at(64, "i"), name: "Longest" },
    { name: "No id" },
    { id: 7, name: "Number id" },
    { id: "fake-dup", name: "First" },
    { id: "fake-dup", name: "Second" },
  ]);
  expect(ids.map((m) => [m.id, m.name])).toEqual([
    [at(64, "i"), "Longest"],
    ["fake-dup", "First"],
  ]);

  const [kept, cutDown, plain] = decodeAuthMethods([
    { id: "fake-a", name: at(100), description: at(500, "d") },
    { id: "fake-b", name: at(101), description: at(501, "d") },
    { id: "fake-c" },
  ]);
  expect(kept).toEqual({
    id: "fake-a",
    name: at(100),
    description: at(500, "d"),
    terminal: false,
    args: [],
    env: {},
  });
  expect(cutDown).toEqual({
    id: "fake-b",
    name: at(100),
    description: at(500, "d"),
    terminal: false,
    args: [],
    env: {},
  });
  expect(plain).toEqual({
    id: "fake-c",
    name: "fake-c",
    description: null,
    terminal: false,
    args: [],
    env: {},
  });

  const terminal = decodeAuthMethods([
    { id: "fake-t1", name: "Type", type: "terminal", args: ["login"] },
    { id: "fake-t2", name: "Meta key", _meta: { "terminal-auth": { command: "fake-login" } } },
    { id: "fake-t3", name: "Meta type", _meta: { type: "terminal" } },
    { id: "fake-f1", name: "Agent", type: "agent" },
    { id: "fake-f2", name: "Env", type: "env_var", _meta: { type: "browser" } },
    { id: "fake-f3", name: "Plain" },
  ]);
  expect(terminal.map((m) => [m.id, m.terminal])).toEqual([
    ["fake-t1", true],
    ["fake-t2", true],
    ["fake-t3", true],
    ["fake-f1", false],
    ["fake-f2", false],
    ["fake-f3", false],
  ]);
  for (const value of [undefined, null, "fake", { id: "x" }]) {
    expect(decodeAuthMethods(value), JSON.stringify(value)).toEqual([]);
  }

  expect(
    decodeCapabilities({
      loadSession: true,
      promptCapabilities: { image: true, audio: true },
      sessionCapabilities: { list: {}, resume: {}, close: {} },
    }),
  ).toEqual({
    loadSession: true,
    listSessions: true,
    resumeSession: true,
    closeSession: true,
    images: true,
    authStatus: false,
    logout: false,
  });
  const none = {
    loadSession: false,
    listSessions: false,
    resumeSession: false,
    closeSession: false,
    images: false,
    authStatus: false,
    logout: false,
  };
  for (const value of [{}, undefined, null, "fake", []]) {
    expect(decodeCapabilities(value), JSON.stringify(value)).toEqual(none);
  }
  expect(
    decodeCapabilities({
      loadSession: "true",
      promptCapabilities: { image: 1 },
      sessionCapabilities: { list: 1, resume: null, close: "yes" },
    }),
  ).toEqual(none);
  expect(decodeCapabilities({ promptCapabilities: true, sessionCapabilities: ["list"] })).toEqual(
    none,
  );
});

const utf8 = (s: string) => Buffer.byteLength(s, "utf8");
const wellFormed = (s: string) =>
  !/[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/.test(s);

test("strings_are_cut_at_character_boundaries", () => {
  const samples = [
    "😀😃🙂🎉",
    "e\u0301a\u0301o\u0301u\u0301",
    "𝔸𝔹ℂ𝔻𐍈",
    "a😀b\u0301c𐍈dé中",
    "plain ascii text",
  ];
  for (const text of samples) {
    const points = Array.from(text);
    for (let n = 0; n <= 12; n++) {
      const chars = cut(text, n);
      expect(chars, `cut(${JSON.stringify(text)}, ${n})`).toBe(points.slice(0, n).join(""));
      expect(wellFormed(chars)).toBe(true);

      let bytes = "";
      for (const p of points) {
        if (utf8(bytes + p) > n) break;
        bytes += p;
      }
      const got = cutBytes(text, n);
      expect(got, `cutBytes(${JSON.stringify(text)}, ${n})`).toBe(bytes);
      expect(utf8(got)).toBeLessThanOrEqual(n);
      expect(wellFormed(got)).toBe(true);
    }
  }
  expect(cut("short", 100)).toBe("short");
  expect(cutBytes("short", 100)).toBe("short");
});

test("control_characters_are_removed", () => {
  expect(clean("a\tb\nc\u202Ed")).toBe("a\tb\nc\u202Ed");
  expect(clean("\u001b[31mfake red\u001b[0m")).toBe("[31mfake red[0m");
  expect(clean("x\u0000y\rz\u0085w")).toBe("xyzw");
  expect(clean("\u0001\u001f\u007f\u0080\u009f")).toBe("");
  expect(clean("keep \u00a0 and é")).toBe("keep \u00a0 and é");
});

test("secrets_are_masked", () => {
  const env = {
    ALPHA_TOKEN: "secret-token-x",
    BETA: "abc1234",
    GAMMA: "secret-token-x-long",
  };
  expect(maskSecrets("one secret-token-x two secret-token-x-long three", env)).toBe(
    "one … two … three",
  );
  expect(maskSecrets("secret-token-xsecret-token-x", env)).toBe("……");
  expect(maskSecrets("keep abc1234 here", env)).toBe("keep abc1234 here");

  const masked = [
    ["Authorization: Bearer abcdefgh12", "abcdefgh12"],
    ["jwt eyJhbGciOiJfake.eyJzdWIiOiJfake.c2lnbmF0dXJlfake end", "eyJhbGciOiJfake"],
    ["url https://u:pa55word@host/ end", "pa55word"],
    ["api_key=abcdefgh1", "abcdefgh1"],
    ['{"token": "abcdefgh1"}', "abcdefgh1"],
    ["word a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6 end", "a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6"],
  ];
  for (const [text, secret] of masked) {
    const out = maskSecrets(text, env);
    expect(out, text).not.toContain(secret);
    expect(out, text).toContain("…");
  }
  expect(maskSecrets("url https://u:pa55word@host/ end", env)).toBe("url https://u:…@host/ end");
  expect(maskSecrets("api_key=abcdefgh1", env)).toBe("api_key=…");
  expect(maskSecrets('{"token": "abcdefgh1"}', env)).toBe('{"token": "…"}');

  for (const text of [
    "token required",
    "word a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p end",
    `letters ${"abcdefghij".repeat(4)} end`,
    "path /usr/local/fake-tools/bin/fake end",
  ]) {
    expect(maskSecrets(text, env), text).toBe(text);
  }
});

test("agent_env_restores_loader_variables", () => {
  const env = {
    PEROUN_AGENT_ENV_NODE_OPTIONS: "--x",
    PEROUN_AGENT_ENV_OTHER: "y",
    HOME: "/h",
  };
  const before = { ...env };
  expect(agentEnv(env)).toEqual({ NODE_OPTIONS: "--x", HOME: "/h", PEROUN_SESSION: "1" });
  expect(env).toEqual(before);
});
