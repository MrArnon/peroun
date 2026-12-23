import { expect, test } from "vitest";
import { allowedSuggestions, createRequestBridge } from "../src/claude/requests.js";
import type { AgentEvent } from "../src/protocol.js";

type Dict = Record<string, unknown>;

const setMode = (destination?: string) => ({
  type: "setMode",
  mode: "acceptEdits",
  ...(destination ? { destination } : {}),
});

const rule = {
  type: "addRules",
  rules: [{ toolName: "Bash" }],
  behavior: "allow",
  destination: "session",
};

const ask = (suggestions: unknown[]) => {
  const events: AgentEvent[] = [];
  const bridge = createRequestBridge((e) => events.push(e));
  const p = bridge.canUseTool(
    "Bash",
    { command: "ls" },
    { signal: new AbortController().signal, suggestions },
  );
  const e = events[events.length - 1] as Dict;
  bridge.respond(e.requestId as string, { kind: "permission", decision: "allowAlways" });
  return { e, p };
};

test("user_settings_set_mode_is_never_applied", async () => {
  const { e, p } = ask([setMode("userSettings"), rule]);
  expect(e.canAllowAlways).toBe(true);
  const result = (await p) as Dict;
  expect(result.updatedPermissions).toEqual([rule]);
  expect(JSON.stringify(result)).not.toContain("userSettings");
});

test("user_settings_set_mode_alone_leaves_no_always_allow", async () => {
  const { e, p } = ask([setMode("userSettings")]);
  expect(e.canAllowAlways).toBe(false);
  expect(await p).not.toHaveProperty("updatedPermissions");
});

test.each(["userSettings", "projectSettings", "localSettings", "cliArg", undefined])(
  "only_session_set_mode_is_kept %s",
  (destination) => {
    expect(allowedSuggestions([setMode(destination)])).toBeUndefined();
  },
);

test("session_set_mode_is_kept_as_it_is", () => {
  expect(allowedSuggestions([setMode("session")])).toEqual([setMode("session")]);
});
