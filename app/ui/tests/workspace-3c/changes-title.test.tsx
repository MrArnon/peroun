import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { setSessionMarks } from "../../src/workspace/sessionMeta";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/changes/ChangesView", async () => {
  const { createElement } = await import("react");
  return { default: () => createElement("p", null, "Fake changes view") };
});

beforeEach(() => {
  localStorage.clear();
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  setSessionMarks("id-fake-named", { name: "", unread: false });
});

test("a_changes_tab_carries_the_session_name", async () => {
  setSessionMarks("id-fake-named", { name: "Fake named work", unread: false });
  localStorage.setItem(
    "peroun.workspace.layout",
    JSON.stringify({ panes: [{ tabs: ["chat:k1"], active: "chat:k1" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([
    { ...live("k1", "/repo/alpha", "ready"), agentSessionId: "id-fake-named" },
  ]);
  render(<App />);
  await screen.findByRole("tab", { name: /Fake named work/ });
  await act(async () => {
    fireEvent.click(await screen.findByRole("button", { name: /^Changes/ }));
  });
  expect(await screen.findByRole("tab", { name: /Changes — Fake named work/ })).toBeTruthy();
});
