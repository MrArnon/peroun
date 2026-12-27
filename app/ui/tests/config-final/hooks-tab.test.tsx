import { cleanup, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { hook, overview, plain, row, settingsView } from "../config-view/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { openTab, renderView, textOf, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
});
afterEach(cleanup);

test("a higher false over a lower true says hooks run and offers turning them off", async () => {
  configMocks.configOverview.mockResolvedValue(
    overview({
      allHooksOff: ["user"],
      effective: [row("disableAllHooks", "local", plain(false))],
    }),
  );
  await renderView();
  await waitRead();
  const panel = await openTab("Hooks");
  expect(textOf(panel)).not.toContain("All hooks are off");
  expect(textOf(panel)).toMatch(/Hooks run: User level turns them off, overridden by Local level/);
  expect(within(panel).getByRole("button", { name: "Turn all hooks off" })).toBeInTheDocument();
  expect(within(panel).queryByRole("button", { name: "Turn hooks back on" })).toBeNull();
});

test("the winning true keeps all hooks off", async () => {
  configMocks.configOverview.mockResolvedValue(
    overview({
      allHooksOff: ["project", "user"],
      effective: [row("disableAllHooks", "project", plain(true))],
    }),
  );
  await renderView();
  await waitRead();
  const panel = await openTab("Hooks");
  expect(textOf(panel)).toMatch(/All hooks are off, set at Project and User levels/);
});

test("a managed hooks-only policy is said above the list", async () => {
  configMocks.configOverview.mockResolvedValue(
    overview({
      settings: [
        settingsView("managed", null, [row("allowManagedHooksOnly", "managed", plain(true))]),
        settingsView("user", "cfg-1", []),
      ],
    }),
  );
  await renderView();
  await waitRead();
  const panel = await openTab("Hooks");
  expect(textOf(panel)).toContain(
    "The managed policy runs managed hooks only; the hooks of other levels do not run",
  );
  cleanup();

  configMocks.configOverview.mockResolvedValue(
    overview({ effective: [row("allowManagedHooksOnly", "managed", plain(false))] }),
  );
  await renderView();
  await waitRead(2);
  expect(textOf(await openTab("Hooks"))).not.toContain("managed hooks only");
});

test("a turned-off hook cannot be edited until it is on", async () => {
  configMocks.configOverview.mockResolvedValue(
    overview({
      hooks: [
        hook("cfg-1/off-0123", "user", "Stop", "fake-off-hook", { on: false }),
        hook("cfg-1/hooks.Stop.0", "user", "Stop", "fake-on-hook"),
      ],
    }),
  );
  await renderView();
  await waitRead();
  const panel = await openTab("Hooks");
  const edits = within(panel).getAllByRole("button", { name: /^Edit hook/ });
  expect(edits.map((b) => (b as HTMLButtonElement).disabled)).toEqual([true, false]);
});
