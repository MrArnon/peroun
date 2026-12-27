import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  AGENTS,
  agentList,
  defaultRow,
  FOUND_UNCONSENTED,
  installAgentMocks,
} from "../agents-choice/fixtures";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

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
  installAgentMocks();
  mocks.listSessions.mockResolvedValue([
    defaultRow("d-fake-1", "Default fake work", "/work/alpha", 900),
  ]);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const sidebar = () => screen.getByRole("complementary", { name: "Sessions" });

test("the_refresh_menu_reads_consent_given_since_launch", async () => {
  await renderApp();
  await waitFor(() => expect(mocks.agentsList).toHaveBeenCalled());
  await screen.findByRole("option", { name: /Default fake work/ });
  const consented = AGENTS.map((a) =>
    a.id === FOUND_UNCONSENTED.id ? { ...a, consented: true } : a,
  );
  mocks.agentsList.mockResolvedValue(agentList(consented));

  fireEvent.click(within(sidebar()).getByRole("button", { name: "Session list actions" }));
  const top = await screen.findByRole("menu", { name: "Session list" });
  fireEvent.click(within(top).getByRole("menuitem", { name: "Refresh agent sessions…" }));
  fireEvent.click(await screen.findByRole("menuitem", { name: FOUND_UNCONSENTED.name }));
  await waitFor(() =>
    expect(mocks.agentsRefreshHistory).toHaveBeenCalledWith(FOUND_UNCONSENTED.id),
  );
  const status = within(sidebar()).getByRole("status");
  await waitFor(() => expect(status).toHaveTextContent(`${FOUND_UNCONSENTED.name}: 7 sessions`));
});
