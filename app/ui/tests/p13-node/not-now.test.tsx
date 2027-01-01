import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mocks, resetApi } from "../workspace/helpers";
import { has, MISSING, renderPanel } from "./helpers";

vi.mock("../../src/ui/platform", () => ({ osName: () => "mac" }));
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const START = Date.UTC(2027, 0, 1, 9, 0, 0);

beforeEach(() => {
  vi.useFakeTimers({ now: START, toFake: ["Date"] });
  resetApi();
  mocks.nodeStatus = vi.fn().mockResolvedValue(MISSING);
  localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("not_now_hides_until_next_start", async () => {
  vi.resetModules();
  await renderPanel("start", MISSING);
  expect(screen.getByText(has("Node.js is needed"))).toBeInTheDocument();
  act(() => {
    fireEvent.click(screen.getByRole("button", { name: "Not now" }));
  });
  expect(screen.queryByText(has("Node.js is needed"))).toBeNull();
  expect(screen.queryByRole("button", { name: "Check again" })).toBeNull();
  const kept = localStorage.getItem("peroun.nodePanelHidden");
  expect(kept, "the hide is stored").not.toBeNull();
  expect(kept).toContain("missing");
  cleanup();

  vi.setSystemTime(START + 60_000);
  const again = await renderPanel("start", MISSING);
  expect(again.container, "hidden for the rest of this start").toBeEmptyDOMElement();
  cleanup();

  vi.setSystemTime(START + 120_000);
  vi.resetModules();
  await renderPanel("start", MISSING);
  expect(screen.getByText(has("Node.js is needed")), "shown at the next start").toBeInTheDocument();
});
