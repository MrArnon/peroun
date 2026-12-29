import { act, cleanup, render } from "@testing-library/react";
import { createElement } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { PlanLimitsSlot } from "../../src/chat/planLimits/PlanLimitsSlot";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

afterEach(() => {
  cleanup();
});

test("plan_limits_stub_renders_nothing", async () => {
  await import("../../src/chat/planLimits/PlanLimits");
  for (const props of [
    { sessionKey: "fake-k1", connection: "inherit", place: "line" as const },
    { connection: "fake-conn", kind: "key", place: "row" as const },
  ]) {
    const { container } = render(createElement(PlanLimitsSlot, props));
    await act(async () => {
      await new Promise((r) => setTimeout(r, 50));
    });
    expect(container.innerHTML, props.place).toBe("");
    cleanup();
  }
});
