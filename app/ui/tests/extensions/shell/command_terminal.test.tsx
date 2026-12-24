import { cleanup, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../../theme/harness";
import { mocks, resetApi } from "../../workspace/helpers";
import { resetExtApi } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../../workspace/helpers")).fitMock());
vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());

beforeEach(() => {
  resetApi();
  resetExtApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(cleanup);

test("command terminals restore without resuming an empty session", async () => {
  // Importing first runs the api mock's factory, which resets the mocks.
  const { default: App } = (await import("../../../src/App")) as { default: ComponentType };
  mocks.ptyOpenResume = vi.fn().mockResolvedValue("pty-new");
  mocks.ptyList.mockResolvedValue([
    { id: "pty-2", sessionId: "", exited: null, title: "Install: tracker" },
    { id: "pty-3", sessionId: "", exited: 0 },
  ]);
  render(<App />);

  expect(await screen.findByRole("tab", { name: /Install: tracker/ })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Close Install: tracker" })).toBeInTheDocument();
  expect(await screen.findByRole("button", { name: "Close Terminal" })).toBeInTheDocument();
  expect(document.querySelectorAll(".tab-session")).toHaveLength(0);
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  expect(mocks.ptyOpenResume).not.toHaveBeenCalled();
});
