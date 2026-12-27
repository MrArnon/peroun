import { expect, test, vi } from "vitest";
import { type Resolve, resolveConfig } from "../src/claude/config.js";

const CWD = "/tmp/alpha/beta-project";

const run = (sources: unknown[], platform: string) =>
  resolveConfig(CWD, {
    resolve: vi.fn<Resolve>(async () => ({ effective: {}, sources })),
    platform,
  });

test("keys that cannot be shown are left out, not the answer", async () => {
  const result = await run(
    [
      {
        source: "user",
        settings: { "": 1, "bad\u0007key": 2, env: { "": "x", SAMPLE_VAR: "x" }, model: "m" },
        path: "/home/someone/.claude/settings.json",
      },
    ],
    "darwin",
  );
  expect(result.error).toBeNull();
  expect(result.tiers[0]?.keys).toEqual(["env.SAMPLE_VAR", "model"]);
});

test("a source loses its control characters and an empty one is dropped", async () => {
  const result = await run(
    [
      { source: "us\u0001er", settings: { model: "m" } },
      { source: "\u0002\u0003", settings: { model: "m" } },
    ],
    "linux",
  );
  expect(result.tiers.map((t) => t.source)).toEqual(["user"]);
});

test("absolute paths follow the platform's rules", async () => {
  const tiers = [
    { source: "user", settings: {}, path: "C:\\Users\\someone\\.claude\\settings.json" },
    { source: "project", settings: {}, path: "/home/someone/.claude/settings.json" },
    { source: "local", settings: {}, path: "\\home\\someone\\settings.json" },
  ];
  const posix = await run(tiers, "linux");
  expect(posix.tiers.map((t) => t.path)).toEqual([
    null,
    "/home/someone/.claude/settings.json",
    null,
  ]);
  const windows = await run(tiers, "win32");
  expect(windows.tiers[0]?.path).toBe("C:\\Users\\someone\\.claude\\settings.json");
});

test("a lone surrogate is left out like a control character", async () => {
  const result = await run(
    [
      {
        source: "us\ud800er",
        settings: { "bad\ud800key": 1, "\udc00": 2, "pair\ud83d\ude00": 3, model: "m" },
        path: "/home/someone/\ud800/settings.json",
      },
    ],
    "linux",
  );
  expect(result.error).toBeNull();
  expect(result.tiers[0]?.source).toBe("user");
  expect(result.tiers[0]?.keys).toEqual(["pair\ud83d\ude00", "model"]);
  expect(result.tiers[0]?.path).toBeNull();
  expect(JSON.stringify(result)).not.toMatch(/\\u[dD][89a-fA-F]/);
});
