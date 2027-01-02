import "@testing-library/jest-dom/vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { NodeStart } from "../../src/workspace/EmptyState";
import { mocks, resetApi } from "../workspace/helpers";
import { has, SEARCHED } from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

beforeEach(() => {
  resetApi();
  mocks.nodeStatus = vi.fn().mockResolvedValue({
    state: "unreadable",
    path: "/fake/bin/node",
    version: null,
    major: null,
    endOfLife: null,
    searched: SEARCHED,
  });
});

afterEach(() => {
  cleanup();
});

test("the_start_area_shows_the_panel_for_an_unreadable_node", async () => {
  render(<NodeStart />);
  expect(await screen.findByText(has("an unreadable version at /fake/bin/node"))).toBeVisible();
});
