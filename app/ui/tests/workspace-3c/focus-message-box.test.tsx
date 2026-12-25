import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

beforeEach(() => {
  localStorage.clear();
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Win32");
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("focus_message_skips_a_card_field_above_the_box", async () => {
  localStorage.setItem(
    "peroun.workspace.layout",
    JSON.stringify({ panes: [{ tabs: ["chat:ka"], active: "chat:ka" }], focus: 0 }),
  );
  mocks.agentList.mockResolvedValue([
    { ...live("ka", "/repo/alpha", "ready"), agentSessionId: "id-a" },
  ]);
  render(<App />);
  const tab = await screen.findByRole("tab", { name: /alpha/ });
  const panel = document.getElementById(tab.getAttribute("aria-controls") ?? "") as HTMLElement;
  const box = await within(panel).findByRole("textbox", { name: "Message" });
  // A request card's own field sits above the message box in the panel.
  const card = document.createElement("textarea");
  card.setAttribute("aria-label", "Feedback");
  panel.prepend(card);
  (document.activeElement as HTMLElement | null)?.blur();

  await act(async () => {
    fireEvent.keyDown(document.body, { key: "l", code: "KeyL", ctrlKey: true });
  });
  await waitFor(() => expect(box).toHaveFocus());
});
