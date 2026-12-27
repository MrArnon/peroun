import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import v8 from "node:v8";
import vm from "node:vm";
import { afterAll, expect, test, vi } from "vitest";
import { createAcpBackend } from "../src/acp/backend.js";
import { createMapper } from "../src/acp/map.js";
import { createRequests } from "../src/acp/requests.js";
import {
  MAX_PERMISSION_OPTION_NAME_CHARS,
  MAX_PERMISSION_OPTIONS,
  MAX_TITLE_CHARS,
  MAX_TOOL_ID_CHARS,
} from "../src/acp/types.js";
import type { AgentSession } from "../src/backend.js";

vi.setConfig({ testTimeout: 60_000 });

v8.setFlagsFromString("--expose-gc");
const gc = vm.runInNewContext("gc") as () => void;
const heap = () => {
  gc();
  gc();
  return process.memoryUsage().heapUsed;
};

const MIB = 1_048_576;
/** Room for maps, closures and the test's own allocations; one kept message is 8 MiB. */
const SLACK = 6 * MIB;
/** Each message arrives as the connection reads it: one line, parsed. */
const message = (value: object) => JSON.parse(JSON.stringify(value));
const fill = (head: string, bytes: number) => head + "x".repeat(bytes - head.length);

/** Builds `n` items, checking the heap every tenth so a leak fails before it grows large. */
const within = (n: number, keptPerItem: number, add: (i: number) => void) => {
  const before = heap();
  for (let i = 0; i < n; i++) {
    add(i);
    if (i % 10 === 9 || i === n - 1) {
      const grown = heap() - before;
      expect(grown, `after ${i + 1}`).toBeLessThan((i + 1) * keptPerItem * 2 + SLACK);
    }
  }
};

test("open_calls_keep_only_their_cut_strings", () => {
  const mapper = createMapper(() => {});
  mapper.startPeriod(false);
  within(200, (MAX_TITLE_CHARS + MAX_TOOL_ID_CHARS) * 2 + 1_024, (i) =>
    mapper.update(
      message({
        sessionUpdate: "tool_call",
        toolCallId: fill(`fake-${i}-`, 2 * MIB),
        title: fill(`fake title ${i}\u0007`, 3 * MIB),
        kind: "execute",
        status: fill(`fake-status-${i}`, 3 * MIB),
      }),
    ),
  );
  mapper.endPeriod();
});

test("open_permissions_keep_only_their_cut_options", () => {
  const requests = createRequests(
    () => {},
    () => ({ name: "Tool", input: {} }),
  );
  const optionBytes = Math.floor((8 * MIB) / MAX_PERMISSION_OPTIONS);
  const keptPerRequest = MAX_PERMISSION_OPTIONS * (MAX_PERMISSION_OPTION_NAME_CHARS * 2 + 256);
  within(32, keptPerRequest, (i) => {
    const options = Array.from({ length: MAX_PERMISSION_OPTIONS }, (_, n) =>
      n % 2 === 0
        ? {
            optionId: `fake-${i}-${n}`,
            name: fill(`Fake ${i} ${n}`, optionBytes),
            kind: "reject_once",
          }
        : { optionId: fill(`fake-${i}-${n}-`, optionBytes), name: "Fake", kind: "allow_once" },
    );
    void requests.ask(message({ sessionId: "s-fake", options }), "s-fake");
  });
  requests.cancelAll();
});

const FAKE = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));
const dir = mkdtempSync(join(tmpdir(), "peroun-acp-kept-"));
const sessions: AgentSession[] = [];
afterAll(async () => {
  await Promise.all(sessions.map((s) => s.close({ quitting: true }).catch(() => {})));
  rmSync(dir, { recursive: true, force: true });
});

test("sessions_keep_only_what_they_decode_from_initialize", async () => {
  const file = join(dir, "big-initialize.json");
  const initialize = {
    protocolVersion: 1,
    agentCapabilities: { loadSession: true },
    authMethods: [{ id: "fake-login", name: fill("Fake login", MIB) }],
    agentInfo: { name: fill("fake-agent", 2 * MIB), version: "0.0.1" },
    _meta: { padding: fill("fake", 4 * MIB) },
  };
  writeFileSync(file, JSON.stringify({ initialize }));
  const backend = createAcpBackend();
  const before = heap();
  for (let i = 0; i < 6; i++) {
    const params = {
      sessionKey: `fake-key-${i}`,
      cwd: dir,
      agent: { program: process.execPath, args: [FAKE, file], name: "fake-agent" },
    };
    sessions.push(await backend.start(params as never, () => {}));
  }
  expect(heap() - before).toBeLessThan(2 * SLACK);
});
