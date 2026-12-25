import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { PluginsPanel } from "../../../src/extensions/plugins/PluginsPanel";
import { live, mocks, resetApi } from "../../workspace/helpers";
import {
  deferred,
  ext,
  type FakeJobs,
  fakeJobs,
  handlers,
  list,
  ok,
  plugin,
  reloaded,
  resetExtApi,
  toasted,
} from "./helpers";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());

let jobs: FakeJobs;

beforeEach(() => {
  resetApi();
  resetExtApi();
  jobs = fakeJobs();
});

afterEach(cleanup);

const props = (over: Partial<PanelProps> = {}): PanelProps => ({
  folder: "/work/alpha",
  jobs: jobs as unknown as PanelProps["jobs"],
  visible: true,
  onOpenTerminal: vi.fn(),
  ...over,
});

const OFFER = /Open sessions keep their plugins until they reload/;

test("stale_reload_pass_keeps_a_newer_offer", async () => {
  handlers.extPlugins = () => ok(list([plugin("alpha"), plugin("beta")]));
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  const first = deferred<ReturnType<typeof reloaded>>();
  ext.agentReloadPlugins.mockImplementationOnce(() => first.promise);
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("switch", { name: "alpha" }));
  fireEvent.click(await screen.findByRole("button", { name: "Reload open sessions" }));
  await waitFor(() => expect(ext.agentReloadPlugins).toHaveBeenCalledTimes(1));

  fireEvent.click(screen.getByRole("switch", { name: "beta" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(2));
  expect(await screen.findByRole("button", { name: "Reload open sessions" })).toBeInTheDocument();

  await act(async () => first.resolve(reloaded(false)));
  await act(async () => {});
  expect(screen.getByText(OFFER)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Reload open sessions" })).toBeInTheDocument();
  expect(toasted(jobs, "Reloaded 1 session")).toBe(true);
});

test("reload_with_no_open_sessions_says_so", async () => {
  handlers.extPlugins = () => ok(list([plugin("alpha")]));
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "closed")]);
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("switch", { name: "alpha" }));
  fireEvent.click(await screen.findByRole("button", { name: "Reload open sessions" }));
  await waitFor(() => expect(toasted(jobs, "No open sessions to reload.")).toBe(true));
  expect(toasted(jobs, "Reloaded 0 sessions")).toBe(false);
  expect(ext.agentReloadPlugins).not.toHaveBeenCalled();
  await waitFor(() => expect(screen.queryByText(OFFER)).toBeNull());
});

test("available_button_is_described_by_the_note", async () => {
  render(<PluginsPanel {...props()} />);
  const show = await screen.findByRole("button", { name: "Show available plugins" });
  expect(show).toHaveAccessibleDescription("This contacts the plugin directories.");
  fireEvent.click(show);
  expect(
    await screen.findByRole("button", { name: "Refresh available plugins" }),
  ).toHaveAccessibleDescription("This contacts the plugin directories.");
});

test("reload_done_in_details_focuses_the_heading", async () => {
  handlers.extPlugins = () => ok(list([plugin("alpha")]));
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("button", { name: "alpha" }));
  const heading = await screen.findByRole("heading", { name: "alpha" });
  fireEvent.click(screen.getByRole("switch", { name: "alpha" }));
  const reload = await screen.findByRole("button", { name: "Reload open sessions" });
  act(() => reload.focus());
  fireEvent.click(reload);
  await waitFor(() => expect(toasted(jobs, "Reloaded 1 session")).toBe(true));
  await waitFor(() => expect(screen.queryByText(OFFER)).toBeNull());
  expect(document.activeElement).toBe(heading);
});
