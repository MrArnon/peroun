import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { AGENTS, openOthers, setUpOthers } from "../config-others/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { renderView, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);

beforeEach(() => {
  resetApi();
  resetConfigApi();
  setUpOthers();
  localStorage.clear();
});
afterEach(cleanup);

const twin = {
  ...AGENTS.agents[0].files[0],
  id: "oth-9",
  level: "project" as const,
  path: "/home/fake/project/.gemini/settings.json",
};

test("file buttons name the level and the agent", async () => {
  configMocks.configOtherAgents = vi.fn().mockResolvedValue({
    agents: [{ ...AGENTS.agents[0], files: [AGENTS.agents[0].files[0], twin] }],
  });
  await renderView();
  await waitRead();
  const panel = await openOthers();
  await waitFor(() =>
    expect(
      within(panel).getByRole("button", { name: "Fake user settings, User, gemini" }),
    ).toBeTruthy(),
  );
  expect(
    within(panel).getByRole("button", { name: "Fake user settings, Project, gemini" }),
  ).toBeTruthy();
});

test("the file text can take focus to scroll", async () => {
  await renderView();
  await waitRead();
  const panel = await openOthers();
  fireEvent.click(await within(panel).findByRole("button", { name: /^Fake user settings/ }));
  const region = await screen.findByRole("region", { name: "Text of Fake user settings" });
  expect(region.tagName).toBe("PRE");
  expect(region).toHaveAttribute("tabindex", "0");
});
