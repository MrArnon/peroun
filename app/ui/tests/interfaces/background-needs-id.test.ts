import { expect, test, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn(() => Promise.resolve(true)));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { agentBackgroundTasks } from "../../src/api";

test("moving_to_the_background_names_one_task", async () => {
  await agentBackgroundTasks("k-fake", "toolu_fake");
  expect(invoke).toHaveBeenCalledWith("agent_background_tasks", {
    key: "k-fake",
    toolUseId: "toolu_fake",
  });
  // The core refuses a call without a tool use id, so the type does too.
  // @ts-expect-error toolUseId is required
  const call = () => agentBackgroundTasks("k-fake");
  expect(typeof call).toBe("function");
});
