import { EventEmitter } from "node:events";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, expect, test, vi } from "vitest";
import { createAcpBackend } from "../src/acp/backend.js";
import { describe, listSessions } from "../src/acp/list.js";
import { runningProcesses, setProcessReporter, stopAllAgents } from "../src/acp/processes.js";
import { createMockBackend } from "../src/mock-backend.js";
import { runStdio } from "../src/stdio.js";

vi.setConfig({ testTimeout: 30_000 });

const FAKE = fileURLToPath(new URL("../../fixtures/acp/fake-agent.mjs", import.meta.url));

class FakeInput extends EventEmitter {
  setEncoding() {}
}
class FakeOutput extends EventEmitter {
  lines: string[] = [];
  write(line: string, cb?: () => void) {
    if (line) this.lines.push(line);
    cb?.();
    return true;
  }
}

const dir = mkdtempSync(join(tmpdir(), "peroun-acp-quit-"));
afterEach(async () => {
  await vi.waitFor(() => expect(runningProcesses()).toBe(0), { timeout: 10_000 });
  setProcessReporter(null);
  rmSync(dir, { recursive: true, force: true });
});

const alive = (pid: number) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};

test("quitting_stops_every_agent_at_once_while_a_listing_and_a_check_wait", async () => {
  const pids: number[] = [];
  setProcessReporter((r) => {
    if (r.running) pids.push(r.pid);
  });
  const scenario = (name: string, extra: object) => {
    const file = join(dir, `${name}.json`);
    writeFileSync(file, JSON.stringify({ log: join(dir, `${name}.log`), ...extra }));
    return { program: process.execPath, args: [FAKE, file], name: "fake-agent" };
  };
  const input = new FakeInput();
  const output = new FakeOutput();
  const done = runStdio(input as never, output as never, createMockBackend(), {
    exit: () => {},
    log: () => {},
    extra: {
      acp: createAcpBackend(),
      tools: { listSessions, describe },
      stopAgents: stopAllAgents,
    },
  });
  const send = (id: number, method: string, params: object) =>
    input.emit("data", `${JSON.stringify({ jsonrpc: "2.0", id, method, params })}\n`);
  const answered = (id: number) => output.lines.some((l) => JSON.parse(l).id === id);
  send(1, "session/start", { sessionKey: "fake-k", cwd: dir, agent: scenario("session", {}) });
  await vi.waitFor(() => expect(answered(1)).toBe(true), { timeout: 10_000 });
  send(2, "agent/listSessions", {
    cwd: dir,
    agent: scenario("list", { delayMs: { "session/list": 60_000 } }),
  });
  send(3, "agent/describe", {
    cwd: dir,
    agent: scenario("check", { delayMs: { initialize: 60_000 } }),
  });
  await vi.waitFor(
    () => expect(readFileSync(join(dir, "list.log"), "utf8")).toContain("session/list"),
    { timeout: 10_000 },
  );
  expect(pids).toHaveLength(3);
  const ended = Date.now();
  input.emit("end");
  await vi.waitFor(() => expect(pids.filter(alive)).toEqual([]), { timeout: 1_000, interval: 20 });
  expect(Date.now() - ended).toBeLessThan(1_000);
  await done;
  expect(answered(2) && answered(3)).toBe(true);
});
