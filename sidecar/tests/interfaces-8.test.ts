import { expect, test } from "vitest";
import { createMockBackend } from "../src/mock-backend.js";
import { createServer } from "../src/server.js";

type Msg = { id?: number; result?: unknown; error?: { code: number; message: string } };

const INVALID_PARAMS = -32602;
const METHOD_NOT_FOUND = -32601;

const WIN = process.platform === "win32";
const ROOT = WIN ? "C:\\" : "/";
const CWD = WIN ? "C:\\fake\\work" : "/tmp/fake-work";
const MAX_CWD_CHARS = 4096;

const PROVENANCE = {
  tiers: [{ source: "userSettings", path: "/tmp/fake-config/settings.json", keys: ["model"] }],
  effective: {
    model: "fake-model",
    envModel: null,
    defaultMode: null,
    outputStyle: null,
    disableAllHooks: false,
    managedHooksOnly: false,
    managedRulesOnly: false,
  },
  error: null,
};

type Extra = Parameters<typeof createServer>[2];

const open = (extra?: unknown) => {
  const lines: string[] = [];
  const server = createServer(createMockBackend(), (l) => lines.push(l), extra as Extra);
  let next = 1;
  const call = async (method: string, params: unknown): Promise<Msg> => {
    const id = next++;
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
    const found = lines.map((l) => JSON.parse(l) as Msg).find((m) => m.id === id);
    if (!found) throw new Error(`no reply for ${method}`);
    return found;
  };
  return call;
};

test("config_resolve_is_routed", async () => {
  const without = open();
  expect((await without("config/resolve", { cwd: CWD })).error?.code).toBe(METHOD_NOT_FOUND);

  const asked: unknown[] = [];
  const call = open({
    config: {
      resolve: async (cwd: unknown) => {
        asked.push(cwd);
        return PROVENANCE;
      },
    },
  });
  const longest = ROOT + "a".repeat(MAX_CWD_CHARS - ROOT.length);
  expect(longest).toHaveLength(MAX_CWD_CHARS);
  for (const params of [
    { cwd: "fake/work" },
    { cwd: "./fake-work" },
    { cwd: "" },
    { cwd: `${longest}b` },
    { cwd: 42 },
    {},
    null,
  ]) {
    const r = await call("config/resolve", params);
    expect(r.error?.code, JSON.stringify(params)?.slice(0, 40)).toBe(INVALID_PARAMS);
  }
  expect(asked).toEqual([]);

  const r = await call("config/resolve", { cwd: CWD });
  expect(r.error).toBeUndefined();
  expect(r.result).toEqual(PROVENANCE);
  const atCap = await call("config/resolve", { cwd: longest });
  expect(atCap.result).toEqual(PROVENANCE);
  expect(asked).toEqual([CWD, longest]);
});
