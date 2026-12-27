import { expect, test } from "vitest";
import { createRequests } from "../src/acp/requests.js";
import { TEXT } from "../src/acp/types.js";
import type { AgentEvent } from "../src/protocol.js";

type Decision = "allowOnce" | "allowAlways" | "deny";

const opt = (optionId: string, kind: string) => ({ optionId, name: optionId, kind });

const answer = async (options: unknown[], decision: Decision) => {
  const events: AgentEvent[] = [];
  const requests = createRequests(
    (e) => events.push(e),
    () => ({ name: "Tool", input: {} }),
  );
  const outcome = requests.ask({ sessionId: "s-fake", options }, "s-fake");
  const card = events.find((e) => e.kind === "permissionRequest") as Extract<
    AgentEvent,
    { kind: "permissionRequest" }
  >;
  requests.respond(card.requestId, { kind: "permission", decision });
  return { card, outcome: await outcome, notices: events.filter((e) => e.kind === "notice") };
};

test("allow_once_never_answers_an_always_option", async () => {
  const r = await answer(
    [opt("fake-always", "allow_always"), opt("fake-no", "reject_once")],
    "allowOnce",
  );
  expect(r.card.canAllowAlways).toBe(true);
  expect(r.card.canAllowOnce).toBe(false);
  expect(r.outcome).toEqual({ outcome: { outcome: "selected", optionId: "fake-no" } });
  expect(r.notices).toEqual([{ kind: "notice", text: TEXT.noAllowOnce }]);
});

test("allow_once_without_a_reject_option_cancels", async () => {
  const r = await answer([opt("fake-always", "allow_always")], "allowOnce");
  expect(r.outcome).toEqual({ outcome: { outcome: "cancelled" } });
  expect(r.notices).toEqual([{ kind: "notice", text: TEXT.noAllowOnce }]);
});

test("allow_always_still_narrows_to_once_and_cards_with_once_carry_no_flag", async () => {
  const r = await answer(
    [opt("fake-once", "allow_once"), opt("fake-no", "reject_always")],
    "allowAlways",
  );
  expect(r.card).not.toHaveProperty("canAllowOnce");
  expect(r.outcome).toEqual({ outcome: { outcome: "selected", optionId: "fake-once" } });
  expect(r.notices).toEqual([]);
});
