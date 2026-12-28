import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { hook, item, levelInfo, overview } from "../config-view/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { levelsList, openTab, renderView, rowWith, textOf, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";
import { escaped, groupOf, heading, isDisabled, preview, setUpRows } from "./fixtures";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());

const RULED = "Fake ruling: the agent reads another config folder, so this level is read-only";
const SAVE_RULED = "Fake ruling: this folder's project settings are read-only now";

const ruled = () => {
  const base = overview();
  return {
    ...base,
    levels: base.levels.map((l) =>
      l.level === "user"
        ? levelInfo(
            "user",
            l.root,
            [...l.items, item("cfg-60", "user", "agent", "fake-user-agent")],
            {
              readOnly: RULED,
            },
          )
        : l.level === "project"
          ? { ...l, items: [...l.items, item("cfg-61", "project", "agent", "fake-project-agent")] }
          : l,
    ),
    hooks: [
      hook("cfg-1/hooks.PreToolUse.0", "user", "PreToolUse", "fake-user-hook"),
      hook("cfg-2/hooks.Stop.0", "project", "Stop", "fake-project-hook"),
    ],
  };
};

beforeEach(() => {
  resetApi();
  resetConfigApi();
  setUpRows();
  localStorage.clear();
  configMocks.configOverview.mockResolvedValue(ruled());
  configMocks.configHookSetOn = vi.fn().mockResolvedValue(preview("settings.json", "fake-p-1"));
  configMocks.configSave = vi.fn().mockRejectedValue(SAVE_RULED);
});
afterEach(cleanup);

const expectRuled = (el: HTMLElement) => {
  expect(isDisabled(el)).toBe(true);
  expect(el).toHaveAccessibleDescription(escaped(RULED));
};

test("read_only_levels_disable_forms", async () => {
  await renderView();
  await waitRead();
  await openTab("Settings");
  expect(textOf(rowWith(levelsList(), RULED, ["User"]))).not.toContain("Project");

  const files = await openTab("Files");
  expectRuled(within(files).getByRole("button", { name: "Delete fake-user-agent, User" }));
  expectRuled(within(files).getByRole("button", { name: "Backups… of fake-user-agent, User" }));
  const writable = within(files).getByRole("button", {
    name: "Delete fake-project-agent, Project",
  });
  expect(isDisabled(writable)).toBe(false);
  expectRuled(
    within(groupOf(heading(files, "Keyboard"), /^New/)).getByRole("button", { name: /^New/ }),
  );

  const hooks = await openTab("Hooks");
  expectRuled(within(hooks).getByRole("switch", { name: "Hook runs: User PreToolUse every" }));
  expectRuled(within(hooks).getByRole("button", { name: "Edit hook: User PreToolUse every" }));
  const open = within(hooks).getByRole("switch", { name: "Hook runs: Project Stop every" });
  expect(isDisabled(open)).toBe(false);

  fireEvent.click(open);
  await waitFor(() => expect(configMocks.configHookSetOn).toHaveBeenCalled());
  const dialog = await screen.findByRole("dialog", { name: /^Review changes to/ });
  fireEvent.click(await within(dialog).findByRole("button", { name: "Save" }));
  await waitFor(() => expect(configMocks.configSave).toHaveBeenCalledWith("fake-p-1"));
  expect((await screen.findAllByText(escaped(SAVE_RULED))).length).toBeGreaterThan(0);
});
