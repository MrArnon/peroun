import { expect, test } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import type { StartParams } from "../src/protocol.js";

const queryFn = () => ({
  [Symbol.asyncIterator]: () => ({ next: () => new Promise<never>(() => {}) }),
  interrupt: async () => {},
  setPermissionMode: async () => {},
  close: () => {},
});

const profileStart: StartParams = {
  sessionKey: "k",
  cwd: "/tmp",
  claudePath: "/bin/agent",
  stripAuthEnv: true,
  settings: { env: {} },
};

async function startError(version: string | null): Promise<string> {
  const backend = createClaudeBackend(queryFn as never, async () => version);
  const outcome = await backend
    .start(profileStart, () => {})
    .then(
      (s) => {
        s.close();
        return null;
      },
      (e: unknown) => (e instanceof Error ? e.message : String(e)),
    );
  expect(outcome).not.toBeNull();
  return outcome ?? "";
}

test("version_errors_name_no_product", async () => {
  const unreadable = await startError(null);
  expect(unreadable).toBe(
    "Could not determine the agent CLI version; connection profiles need 2.1.327 or newer",
  );

  const old = await startError("2.1.300 (Claude Code)");
  expect(old).toBe(
    "Agent CLI 2.1.300 is too old for connection profiles; update to 2.1.327 or newer",
  );

  for (const message of [unreadable, old]) {
    expect(message).not.toContain("Claude");
  }
});
