import { expect, test } from "vitest";
import { createClaudeBackend } from "../src/claude/backend.js";
import { createRequestBridge } from "../src/claude/requests.js";
import type { AgentEvent, StartParams } from "../src/protocol.js";

type Dict = Record<string, unknown>;

const setup = () => {
  const events: AgentEvent[] = [];
  const bridge = createRequestBridge((e) => events.push(e));
  const ask = (opts: Dict) => {
    const p = bridge.canUseTool(
      "Bash",
      { command: "ls" },
      {
        signal: new AbortController().signal,
        ...opts,
      },
    );
    const e = events[events.length - 1] as Dict;
    return { p, e };
  };
  return { bridge, ask };
};

const bypass = { type: "setMode", mode: "bypassPermissions", destination: "session" };
const rule = {
  type: "addRules",
  rules: [{ toolName: "Bash" }],
  behavior: "allow",
  destination: "session",
};

test("query_options_ask_when_auto_mode_cannot_check", async () => {
  let options: Dict = {};
  const queryFn = ({ options: o }: { options: Dict }) => {
    options = o;
    return {
      [Symbol.asyncIterator]: () => ({ next: () => new Promise(() => {}) }),
      interrupt: async () => {},
      setPermissionMode: async () => {},
      close: () => {},
    };
  };
  const params: StartParams = { sessionKey: "k1", cwd: "/tmp/work", claudePath: "/opt/claude" };
  await createClaudeBackend(queryFn as never).start(params, () => {});
  expect(options.askWhenAutoModeCannotCheck).toBe(true);
});

test("unchecked_request_has_no_always_allow", async () => {
  const { bridge, ask } = setup();
  const { p, e } = ask({ suggestions: [rule], autoModeUnchecked: true });
  expect(e).toMatchObject({
    kind: "permissionRequest",
    canAllowAlways: false,
    autoModeUnchecked: true,
  });
  bridge.respond(e.requestId as string, { kind: "permission", decision: "allowAlways" });
  const result = (await p) as Dict;
  expect(result.behavior).toBe("allow");
  expect(result).not.toHaveProperty("updatedPermissions");
});

test("checked_request_carries_no_unchecked_flag", () => {
  const { ask } = setup();
  const { e } = ask({ suggestions: [rule] });
  expect(e.canAllowAlways).toBe(true);
  expect(e).not.toHaveProperty("autoModeUnchecked");
});

test("bypass_suggestion_never_reaches_the_ui_or_the_sdk", async () => {
  const { bridge, ask } = setup();
  const { p, e } = ask({ suggestions: [bypass, rule] });
  expect(JSON.stringify(e)).not.toContain("bypassPermissions");
  expect(e.canAllowAlways).toBe(true);
  bridge.respond(e.requestId as string, { kind: "permission", decision: "allowAlways" });
  const result = (await p) as Dict;
  expect(result.updatedPermissions).toEqual([rule]);
  expect(JSON.stringify(result)).not.toContain("bypassPermissions");
});

test.each([bypass, { type: "setMode", mode: "yolo" }, { type: "setMode" }])(
  "disallowed_set_mode_alone_leaves_no_always_allow %j",
  async (suggestion) => {
    const { bridge, ask } = setup();
    const { p, e } = ask({ suggestions: [suggestion] });
    expect(e.canAllowAlways).toBe(false);
    bridge.respond(e.requestId as string, { kind: "permission", decision: "allowAlways" });
    expect(await p).not.toHaveProperty("updatedPermissions");
  },
);

test("allowed_set_mode_suggestion_is_kept", async () => {
  const { bridge, ask } = setup();
  const plan = { type: "setMode", mode: "acceptEdits", destination: "session" };
  const { p, e } = ask({ suggestions: [plan] });
  bridge.respond(e.requestId as string, { kind: "permission", decision: "allowAlways" });
  expect(((await p) as Dict).updatedPermissions).toEqual([plan]);
});
