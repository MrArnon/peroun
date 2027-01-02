import { afterEach, expect, test, vi } from "vitest";
import { sceneFor } from "../../src/demo/scenes";
import { STEPS } from "../../src/demo/steps";
import { COLLAPSE_DEFAULT_KEY } from "../../src/groupPrefs";

afterEach(() => {
  vi.useRealTimers();
});

test.each(["p13-quit-dialog", "p13-interrupted"] as const)(
  "building scene %s starts nothing; its step drives it",
  (state) => {
    vi.useFakeTimers();
    sceneFor(state, Date.now());
    expect(vi.getTimerCount()).toBe(0);
    expect(typeof STEPS[state]).toBe("function");
  },
);

test("the drafts scene opens the history groups, where the pencils sit", () => {
  const scene = sceneFor("p13-drafts", Date.now());
  expect(scene.storage[COLLAPSE_DEFAULT_KEY]).toBe("false");
  expect(Object.keys(JSON.parse(scene.storage["peroun.drafts"] ?? "{}"))).toHaveLength(2);
});

test("the terminal notice switch previews the core's three hook entries", () => {
  const hooks = sceneFor("p10-terminal-notify", Date.now()).release11?.hooks;
  const events = (hooks?.adding.commands ?? []).map((c) => c.split(":")[0]);
  expect(events).toEqual(["hooks.UserPromptSubmit", "hooks.Notification", "hooks.Stop"]);
  expect(JSON.stringify(hooks?.adding.diff)).toMatch(/UserPromptSubmit/);
});
