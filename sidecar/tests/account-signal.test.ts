import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import { accountSignal } from "../src/claude/accountSignal.js";

type Frame = Record<string, unknown>;

const recorded = JSON.parse(
  readFileSync(
    fileURLToPath(
      new URL("../../fixtures/release-1-1/account/session-not-signed-in.json", import.meta.url),
    ),
    "utf8",
  ),
) as { frames: Frame[] };

const frame = (type: string): Frame => {
  const found = recorded.frames.find((f) => f.type === type);
  if (!found) throw new Error(`no ${type} frame in the fixture`);
  return found;
};

const TEXT = String(frame("assistant").text);

// The recorded frames as the agent library hands them over.
const init = {
  type: "system",
  subtype: "init",
  apiKeySource: frame("system").apiKeySource,
  session_id: "s-fake-1",
};
const assistant = (error: unknown): Frame => ({
  type: "assistant",
  error,
  message: { role: "assistant", content: [{ type: "text", text: TEXT }] },
  parent_tool_use_id: null,
  session_id: "s-fake-1",
  uuid: "00000000-0000-4000-8000-000000000001",
});
const result = {
  type: "result",
  subtype: frame("result").subtype,
  is_error: frame("result").is_error,
  result: frame("result").result,
  session_id: "s-fake-1",
};

test("the_ruled_error_names_the_connection", () => {
  expect(frame("assistant").error).toBe("authentication_failed");
  for (const connection of ["inherit", "acct-fake-1", "acct-fake-2"]) {
    expect(accountSignal(assistant("authentication_failed"), connection)).toBe(connection);
  }
  expect(accountSignal({ ...assistant("authentication_failed"), message: undefined }, "acct-fake-1")).toBe(
    "acct-fake-1",
  );
});

test("other_errors_name_nothing", () => {
  for (const error of [
    "billing_error",
    "rate_limit",
    "invalid_request",
    "server_error",
    "unknown",
    "Authentication_Failed",
    "authentication_failed ",
    undefined,
    null,
    42,
  ]) {
    expect(accountSignal(assistant(error), "acct-fake-1"), String(error)).toBeNull();
  }
  for (const event of [
    init,
    result,
    { type: "user", error: "authentication_failed", message: { role: "user", content: TEXT } },
    { type: "system", subtype: "api_error", error: "rate_limit" },
    { type: "assistant", message: { role: "assistant", content: [{ type: "text", text: TEXT }] } },
    new Error(TEXT),
    TEXT,
    "authentication_failed",
    null,
    undefined,
    0,
    [],
    {},
  ]) {
    expect(accountSignal(event, "acct-fake-1")).toBeNull();
  }
});
