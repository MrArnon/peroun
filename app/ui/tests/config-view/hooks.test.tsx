import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../workspace/helpers";
import { hook, overview } from "./fixtures";
import { configMocks, resetConfigApi } from "./mocks";
import { codeTexts, follows, openTab, renderView, rowWith, textOf, waitRead } from "./render";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () => (await import("./mocks")).createConfigApiMock());

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
});

afterEach(() => {
  cleanup();
});

const HOOKS = [
  hook("cfg-3/hooks.Stop.0", "local", "Stop", "fake-stop-hook --done"),
  hook("cfg-1/hooks.PostToolUse.0", "user", "PostToolUse", "fake-post-hook", { on: false }),
  hook("cfg-2/hooks.PreToolUse.0", "project", "PreToolUse", "fake-pre-hook --check", {
    matcher: "Bash",
    timeout: 30,
  }),
];

test("hooks_tab_lists_by_event", async () => {
  configMocks.configOverview.mockResolvedValue(
    overview({
      hooks: HOOKS,
      allHooksOff: ["project", "user"],
      status: "Fake status: 1 turned-off hook could not be read",
    }),
  );
  await renderView();
  await waitRead();
  const panel = await openTab("Hooks");

  const heading = (name: string) =>
    within(panel).getByRole("heading", { name: new RegExp(`^${name}\\b`) });
  const pre = heading("PreToolUse");
  const post = heading("PostToolUse");
  const stop = heading("Stop");
  expect(follows(pre, post)).toBe(true);
  expect(follows(post, stop)).toBe(true);

  expect(codeTexts(panel)).toEqual(
    expect.arrayContaining(["fake-pre-hook --check", "fake-post-hook", "fake-stop-hook --done"]),
  );
  const preRow = rowWith(panel, "fake-pre-hook --check", ["Project"]);
  expect(textOf(preRow)).toContain("Bash");
  expect(textOf(preRow)).toContain("30");
  expect(textOf(preRow)).not.toMatch(/\bOff\b/);
  expect(textOf(preRow)).not.toContain("fake-post-hook");
  const postRow = rowWith(panel, "fake-post-hook", ["User"]);
  expect(textOf(postRow)).toContain("every");
  expect(textOf(postRow)).toMatch(/\bOff\b/);
  expect(textOf(postRow)).not.toContain("fake-pre-hook");
  const stopRow = rowWith(panel, "fake-stop-hook --done", ["Local"]);
  expect(textOf(stopRow)).not.toMatch(/\bOff\b/);

  expect(textOf(panel)).toMatch(/All hooks are off, set at Project and User levels?/);
  expect(within(panel).getByRole("button", { name: "Turn hooks back on" })).toBeInTheDocument();
  expect(within(panel).queryByRole("button", { name: "Turn all hooks off" })).toBeNull();
  expect(within(panel).getByText("Fake status: 1 turned-off hook could not be read")).toBeVisible();
  expect(within(panel).getByRole("button", { name: "Add hook" })).toBeInTheDocument();

  configMocks.configOverview.mockResolvedValue(overview({ hooks: HOOKS }));
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await waitRead(2);
  const after = screen.getByRole("tabpanel");
  expect(textOf(after)).not.toContain("All hooks are off");
  expect(within(after).getByRole("button", { name: "Turn all hooks off" })).toBeInTheDocument();
  expect(within(after).queryByRole("button", { name: "Turn hooks back on" })).toBeNull();
  expect(textOf(after)).not.toContain("Fake status");
});
