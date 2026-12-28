import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PluginItems } from "../../src/config/types";
import { hook, item, overview } from "../config-view/fixtures";
import { configMocks, deferred, resetConfigApi } from "../config-view/mocks";
import {
  codeTexts,
  follows,
  openTab,
  pressableWith,
  renderView,
  rowWith,
  textOf,
  waitRead,
} from "../config-view/render";
import { resetApi } from "../workspace/helpers";
import { escaped, heading, PLUGIN, PLUGIN_LINE, setUpRows, withLevelItems } from "./fixtures";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);

beforeEach(() => {
  resetApi();
  resetConfigApi();
  setUpRows();
  localStorage.clear();
});
afterEach(cleanup);

const STATUS = "Fake: 1 plugin folder outside the agent's folders was not read";

const PLUGIN_ITEMS: PluginItems = {
  items: [
    item("plg-1", "user", "agent", "demo-tools:fake-planner", {
      plugin: PLUGIN,
      readOnly: PLUGIN_LINE,
      description: "Fake plugin planner",
      path: "/home/fake/.agent/plugins/demo-tools/agents/fake-planner.md",
    }),
  ],
  hooks: [],
  status: STATUS,
};

test("plugin_rows_show_their_plugin", async () => {
  configMocks.configOverview.mockResolvedValue(
    withLevelItems([
      item("cfg-12", "project", "agent", "fake-reviewer", { description: "Fake level reviewer" }),
    ]),
  );
  const plugins = deferred<PluginItems>();
  configMocks.configPluginItems.mockReturnValueOnce(plugins.promise);
  configMocks.configOpen.mockResolvedValue("/fake/opened/plg-1.md");
  const { openEditor } = await renderView();
  await waitRead();
  await waitFor(() => expect(configMocks.configPluginItems).toHaveBeenCalledWith(null));
  const panel = await openTab("Files");

  expect(codeTexts(panel)).toContain("fake-reviewer");
  expect(textOf(panel)).not.toContain("demo-tools:fake-planner");
  await act(async () => plugins.resolve(PLUGIN_ITEMS));
  await waitFor(() => expect(codeTexts(panel)).toContain("demo-tools:fake-planner"));

  const levelRow = rowWith(panel, "fake-reviewer", ["Project"]);
  const pluginRow = rowWith(panel, "demo-tools:fake-planner", ["From plugin", PLUGIN]);
  expect(follows(heading(panel, "Agents"), pluginRow)).toBe(true);
  expect(follows(levelRow, pluginRow)).toBe(true);
  expect(textOf(pluginRow)).not.toContain("fake-reviewer");
  expect(codeTexts(pluginRow)).toContain(PLUGIN);
  expect(textOf(pluginRow)).toContain(PLUGIN_LINE);
  for (const b of within(pluginRow).queryAllByRole("button")) {
    expect(b.textContent ?? "").not.toMatch(/Delete|Backups/);
    expect(b.getAttribute("aria-label") ?? "").not.toMatch(/Delete|Backups/);
  }
  expect(within(pluginRow).queryByRole("button", { name: /^Delete/ })).toBeNull();
  expect(within(pluginRow).queryByRole("button", { name: /^Backups/ })).toBeNull();
  expect(within(levelRow).getByRole("button", { name: /^Delete/ })).toBeInTheDocument();

  expect((await screen.findAllByText(escaped(STATUS))).length).toBeGreaterThan(0);

  fireEvent.click(pressableWith(pluginRow, "demo-tools:fake-planner"));
  await waitFor(() => expect(configMocks.configOpen).toHaveBeenCalledWith("plg-1"));
  await waitFor(() => expect(openEditor).toHaveBeenCalledWith("/fake/opened/plg-1.md"));
});

test("plugin_hooks_have_no_controls", async () => {
  configMocks.configOverview.mockResolvedValue(
    overview({
      hooks: [
        hook("cfg-1/hooks.PreToolUse.0", "user", "PreToolUse", "fake-level-hook"),
        hook("cfg-1/hooks.Stop.0", "user", "Stop", "fake-stop-hook"),
      ],
    }),
  );
  configMocks.configPluginItems.mockResolvedValue({
    items: [],
    hooks: [
      hook("plg-2/fake-key", "user", "PreToolUse", "fake-plugin-hook --token •••", {
        plugin: PLUGIN,
        editable: false,
        runnable: false,
      }),
    ],
    status: null,
  } satisfies PluginItems);
  await renderView();
  await waitRead();
  const panel = await openTab("Hooks");
  await waitFor(() => expect(codeTexts(panel)).toContain("fake-plugin-hook --token •••"));

  const pluginRow = rowWith(panel, "fake-plugin-hook --token •••", ["From plugin", PLUGIN]);
  expect(textOf(pluginRow)).not.toContain("fake-level-hook");
  expect(codeTexts(pluginRow)).toContain(PLUGIN);
  expect(follows(heading(panel, "PreToolUse"), pluginRow)).toBe(true);
  expect(follows(pluginRow, heading(panel, "Stop"))).toBe(true);
  expect(within(pluginRow).queryAllByRole("switch")).toHaveLength(0);
  expect(within(pluginRow).queryAllByRole("checkbox")).toHaveLength(0);
  for (const b of within(pluginRow).queryAllByRole("button")) {
    const words = `${b.textContent ?? ""} ${b.getAttribute("aria-label") ?? ""}`;
    expect(words).not.toMatch(/Edit|Remove|Test run|\bRun\b/i);
  }

  const levelRow = rowWith(panel, "fake-level-hook", ["User"]);
  expect(within(levelRow).getByRole("switch")).toBeInTheDocument();
  expect(within(levelRow).getByRole("button", { name: /^Edit/ })).toBeInTheDocument();
});
