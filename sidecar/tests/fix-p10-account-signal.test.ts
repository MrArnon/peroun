import { expect, test, vi } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

vi.mock("../src/claude/accountSignal.js", () => ({
  accountSignal: (_event: unknown, connection: string) => connection,
}));

const failing = () => ({
  [Symbol.asyncIterator]: () => ({ next: () => Promise.reject(new Error("fake failure")) }),
  interrupt: async () => {},
  setPermissionMode: async () => {},
  close: () => {},
});

const accountOf = async (extra: Partial<StartParams>) => {
  const events: AgentEvent[] = [];
  const backend = createClaudeBackend(failing as never, async () => "2.1.355");
  const params = { sessionKey: "k-fake", cwd: "/tmp", claudePath: "/bin/claude", ...extra };
  const s = await backend.start(params as StartParams, (e) => events.push(e));
  await vi.waitFor(() => expect(events.some((e) => e.kind === "authRequired")).toBe(true));
  s.close();
  const found = events.find((e) => e.kind === "authRequired") as { account?: string };
  return found.account;
};

test("the_sign_in_signal_names_the_session_connection", async () => {
  expect(await accountOf({ connection: "acct-fake-1" })).toBe("acct-fake-1");
  expect(await accountOf({})).toBe("inherit");
});
