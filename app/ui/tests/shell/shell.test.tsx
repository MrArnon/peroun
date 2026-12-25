import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const WIDTH_KEY = "peroun.sidebarWidth";

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const activity = () => within(screen.getByRole("navigation", { name: "Activity" }));
const storedWidth = () => Number(localStorage.getItem(WIDTH_KEY));
const press = (key: string) =>
  fireEvent.keyDown(screen.getByRole("separator", { name: "Resize sidebar" }), { key });

test("activity_bar_switches_views", async () => {
  await renderApp();
  const sessions = activity().getByRole("button", { name: "Sessions" });
  const settings = activity().getByRole("button", { name: "Settings" });
  expect(sessions).toHaveAttribute("aria-pressed", "true");
  expect(settings).toHaveAttribute("aria-pressed", "false");
  expect(screen.getByRole("complementary", { name: "Sessions" })).toBeInTheDocument();

  fireEvent.click(settings);
  expect(screen.getByRole("complementary", { name: "Settings" })).toBeInTheDocument();
  expect(screen.queryByRole("complementary", { name: "Sessions" })).not.toBeInTheDocument();
  expect(settings).toHaveAttribute("aria-pressed", "true");
  expect(sessions).toHaveAttribute("aria-pressed", "false");

  fireEvent.click(sessions);
  expect(screen.getByRole("complementary", { name: "Sessions" })).toBeInTheDocument();
  expect(screen.getByRole("heading", { level: 1, name: "Peroun" })).toBeInTheDocument();
});

test("active_item_toggles_sidebar_collapse", async () => {
  await renderApp();
  const sessions = activity().getByRole("button", { name: "Sessions" });
  expect(screen.getByRole("complementary")).toBeInTheDocument();

  fireEvent.click(sessions);
  expect(screen.queryByRole("complementary")).not.toBeInTheDocument();
  expect(sessions).toHaveAttribute("aria-pressed", "false");

  fireEvent.click(sessions);
  expect(screen.getByRole("complementary", { name: "Sessions" })).toBeInTheDocument();
  expect(sessions).toHaveAttribute("aria-pressed", "true");

  fireEvent.click(activity().getByRole("button", { name: "Settings" }));
  fireEvent.click(activity().getByRole("button", { name: "Settings" }));
  expect(screen.queryByRole("complementary")).not.toBeInTheDocument();
});

test("sidebar_resize_by_keyboard_and_clamped", async () => {
  localStorage.setItem(WIDTH_KEY, "300");
  await renderApp();
  const handle = screen.getByRole("separator", { name: "Resize sidebar" });
  expect(handle).toHaveAttribute("aria-orientation", "vertical");

  press("ArrowRight");
  expect(storedWidth()).toBe(316);
  press("ArrowLeft");
  press("ArrowLeft");
  expect(storedWidth()).toBe(284);

  for (let i = 0; i < 40; i++) press("ArrowLeft");
  expect(storedWidth()).toBe(220);
  for (let i = 0; i < 40; i++) press("ArrowRight");
  expect(storedWidth()).toBe(480);
});

test("sidebar_width_persists_and_survives_storage_errors", async () => {
  localStorage.setItem(WIDTH_KEY, "350");
  const first = await renderApp();
  const sidebar = screen.getByRole("complementary");
  expect(sidebar.style.width || sidebar.parentElement?.style.width).toBe("350px");
  press("ArrowRight");
  expect(storedWidth()).toBe(366);
  first.unmount();

  await renderApp();
  const again = screen.getByRole("complementary");
  expect(again.style.width || again.parentElement?.style.width).toBe("366px");
  cleanup();

  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new Error("denied");
  });
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("denied");
  });
  await renderApp();
  expect(screen.getByRole("complementary")).toBeInTheDocument();
  expect(() => press("ArrowRight")).not.toThrow();
  expect(screen.getByRole("separator", { name: "Resize sidebar" })).toBeInTheDocument();
});

test("settings_shows_appearance_and_connections", async () => {
  await renderApp();
  fireEvent.click(activity().getByRole("button", { name: "Settings" }));
  const sidebar = screen.getByRole("complementary", { name: "Settings" });
  const appearance = await within(sidebar).findByRole("heading", { name: "Appearance" });
  const connections = within(sidebar).getByRole("heading", { name: "Connections" });
  expect(appearance).toBeInTheDocument();
  expect(connections).toBeInTheDocument();
  expect(within(sidebar).getByRole("combobox", { name: "Theme" })).toBeInTheDocument();
  expect(await within(sidebar).findAllByText("Use my settings")).not.toHaveLength(0);
  expect(screen.queryByRole("button", { name: "Profiles" })).not.toBeInTheDocument();
});

test("status_bar_hides_default_profile", async () => {
  mocks.profilesList.mockResolvedValue([
    { id: "inherit", name: "Use my settings" },
    { id: "p1", name: "Work gateway" },
  ]);
  mocks.agentList.mockResolvedValue([{ ...live("k1", "/work/alpha", "ready"), profileId: "p1" }]);
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  act(() => {
    listeners.agentEvent?.({
      sessionKey: "k1",
      event: {
        kind: "ready",
        agentSessionId: "a1",
        model: "m",
        permissionMode: "plan",
        cwd: "/work/alpha",
        mcpServers: [],
        slashCommands: [],
      } as never,
    });
  });
  const footer = screen.getByRole("contentinfo");
  await waitFor(() => expect(footer).toHaveTextContent("Work gateway"));
  expect(footer).not.toHaveTextContent(/\bplan\b/i);

  cleanup();
  mocks.agentList.mockResolvedValue([
    { ...live("k2", "/work/beta", "ready"), profileId: "inherit" },
  ]);
  await renderApp();
  await screen.findByRole("tab", { name: /beta/ });
  expect(screen.getByRole("contentinfo")).not.toHaveTextContent("Use my settings");
  expect(screen.getByRole("contentinfo")).not.toHaveTextContent("Work gateway");
});

test("theme_switch_only_in_settings", async () => {
  await renderApp();
  expect(screen.queryByRole("combobox", { name: "Theme" })).not.toBeInTheDocument();
  expect(
    within(screen.getByRole("contentinfo")).queryByRole("combobox", { name: "Theme" }),
  ).not.toBeInTheDocument();

  fireEvent.click(activity().getByRole("button", { name: "Settings" }));
  const select = within(screen.getByRole("complementary", { name: "Settings" })).getByRole(
    "combobox",
    { name: "Theme" },
  );
  expect(screen.getAllByRole("combobox", { name: "Theme" })).toHaveLength(1);
  fireEvent.change(select, { target: { value: "dark" } });
  expect(document.documentElement.dataset.theme).toBe("dark");

  fireEvent.click(activity().getByRole("button", { name: "Sessions" }));
  expect(screen.queryByRole("combobox", { name: "Theme" })).not.toBeInTheDocument();
  expect(
    within(screen.getByRole("contentinfo")).queryByRole("combobox", { name: "Theme" }),
  ).not.toBeInTheDocument();
});
