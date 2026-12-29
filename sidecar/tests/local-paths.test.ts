import { expect, test } from "vitest";
import type { AgentTools } from "../src/backend.js";
import { createMockBackend } from "../src/mock-backend.js";
import { createServer } from "../src/server.js";

const WIN = process.platform === "win32";
const PROGRAM = WIN ? "C:\\fake-agent\\fake-agent.exe" : "/opt/fake-agent/fake-agent";
const WORK = WIN ? "C:\\fake-work" : "/tmp/fake-work";
const REFUSED = WIN
  ? ["\\\\host\\share\\x", "\\\\?\\C:\\x", "\\\\.\\pipe\\x", "\\x", "/x", "C:x"]
  : ["//host/share/x", "relative/x"];

function open() {
  const lines: string[] = [];
  const seen: unknown[] = [];
  const tools: AgentTools = {
    listSessions: async () => ({ supported: false, sessions: [], truncated: false, dropped: 0 }),
    describe: async (_agent, cwd) => {
      seen.push(cwd);
      return {
        protocolVersion: 1,
        name: null,
        version: null,
        loadSession: false,
        listSessions: false,
        resumeSession: false,
        closeSession: false,
        images: false,
        authMethods: [],
        authStatus: false,
        logout: false,
      };
    },
  };
  const server = createServer(createMockBackend(), (l) => lines.push(l), { tools });
  let next = 1;
  const call = async (params: unknown) => {
    const id = next++;
    await server.handle(JSON.stringify({ jsonrpc: "2.0", id, method: "agent/describe", params }));
    return lines.map((l) => JSON.parse(l)).find((m) => m.id === id);
  };
  return { call, seen };
}

test("agent_paths_must_be_local", async () => {
  const h = open();
  const agent = (program: string) => ({ program, args: [], name: "fake-agent" });
  for (const path of REFUSED) {
    expect((await h.call({ agent: agent(PROGRAM), cwd: path })).error?.code, path).toBe(-32602);
    expect((await h.call({ agent: agent(path), cwd: WORK })).error?.code, path).toBe(-32602);
  }
  expect((await h.call({ agent: agent(PROGRAM), cwd: WORK })).error).toBeUndefined();
  expect(h.seen).toEqual([WORK]);
});
