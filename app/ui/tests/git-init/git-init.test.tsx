import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const KEY = "peroun.initGit";
const LABEL = "Create a git repository when a folder has none";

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
  mocks.knownRepos.mockResolvedValue(["/work/alpha"]);
});

afterEach(cleanup);

const openSettings = () => {
  fireEvent.click(
    within(screen.getByRole("navigation", { name: "Activity" })).getByRole("button", {
      name: "Settings",
    }),
  );
  return screen.getByRole("complementary", { name: "Settings" });
};

const startSession = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/alpha" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  return mocks.agentStart.mock.calls[0][0] as Record<string, unknown>;
};

test("setting_on_by_default_and_persists", async () => {
  await renderApp();
  const box = await within(openSettings()).findByRole("checkbox", { name: LABEL });
  expect(box).toBeChecked();

  fireEvent.click(box);
  expect(box).not.toBeChecked();
  expect(localStorage.getItem(KEY)).toBe("false");

  cleanup();
  await renderApp();
  expect(within(openSettings()).getByRole("checkbox", { name: LABEL })).not.toBeChecked();
});

test("start_sends_init_flag", async () => {
  await renderApp();
  const first = await startSession();
  expect(first.initGit).toBe(true);

  cleanup();
  mocks.agentStart.mockClear();
  localStorage.setItem(KEY, "false");
  await renderApp();
  const second = await startSession();
  expect(second.initGit).toBe(false);
});

test("created_notice_shown", async () => {
  mocks.agentList.mockResolvedValue([live("k1", "/work/alpha", "ready")]);
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });

  act(() => {
    listeners.agentEvent?.({
      sessionKey: "k1",
      event: { kind: "notice", text: "Created a git repository in /work/alpha" },
    });
  });

  expect(await screen.findByText("Created a git repository in /work/alpha")).toBeInTheDocument();
});
