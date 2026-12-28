import { expect, test } from "vitest";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";

type Action = Parameters<typeof reduce>[1];

const run = (events: Record<string, unknown>[], from: ChatState = initialChatState()) =>
  events.reduce<ChatState>((s, e) => reduce(s, e as Action), from);

const view = (s: ChatState) => s as unknown as Record<string, unknown>;

// Which kinds are pending, whatever shape the state keeps them in.
const pending = (s: ChatState): string[] => {
  const p = view(s).pendingOptions as unknown;
  if (!p) return [];
  if (p instanceof Set) return [...(p as Set<string>)].sort();
  if (Array.isArray(p)) return [...(p as string[])].sort();
  return Object.entries(p as Record<string, unknown>)
    .filter(([, v]) => v !== undefined && v !== null && v !== false)
    .map(([k]) => k)
    .sort();
};

const modelsEvent = {
  kind: "models",
  models: [{ value: "m2", displayName: "Fake Two", description: "", effortLevels: ["low"] }],
  current: "m2",
  effort: "low",
};

test("a_pick_before_the_answer_says_it_waits", () => {
  const queued = run([{ kind: "optionsQueued", mode: "plan", model: "m2", effort: "low" }]);
  expect(view(queued).mode).toBe("plan");
  expect(view(queued).model).toBe("m2");
  expect(view(queued).effort).toBe("low");
  expect(pending(queued)).toEqual(["effort", "mode", "model"]);

  const moded = run([{ kind: "modeChanged", mode: "plan" }], queued);
  expect(pending(moded)).toEqual(["effort", "model"]);
  const listed = run([modelsEvent], moded);
  expect(pending(listed)).toEqual([]);
});

test("a_pending_mode_wins_over_the_settings_mode", () => {
  const queued = run([
    { kind: "modeRequested", mode: null },
    { kind: "optionsQueued", mode: "plan" },
  ]);
  const after = run([{ kind: "settingsMode", mode: "acceptEdits" }], queued);
  expect(view(after).mode).toBe("plan");
  expect(pending(after)).toEqual(["mode"]);
});

test("a_failed_pending_mode_holds_back_the_message", () => {
  const sent = run([
    { kind: "userPrompt", text: "first held", uuid: "uuid-fake-0001" },
    { kind: "userPrompt", text: "second held", uuid: "uuid-fake-0002" },
    { kind: "userPrompt", text: "kept", uuid: "uuid-fake-0003" },
  ]);
  const back = run(
    [
      {
        kind: "promptsReturned",
        prompts: [
          { uuid: "uuid-fake-0001", text: "first held" },
          { uuid: "uuid-fake-0002", text: "second held" },
        ],
      },
    ],
    sent,
  );
  const users = back.items.filter((i) => i.kind === "user") as unknown as { text: string }[];
  expect(users.map((u) => u.text)).toEqual(["kept"]);
});
