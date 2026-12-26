import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { defaultRow, FOUND_ONE, installAgentMocks, listedRow } from "./fixtures";

const loads = vi.hoisted(() => ({ listed: 0 }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/ListedSession", async (importOriginal) => {
  loads.listed++;
  return importOriginal();
});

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
    listedRow(FOUND_ONE.id, "acp-fake-1", "Listed fake work", "/work/alpha", 800),
  ]);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("listed_session_is_lazy", async () => {
  await renderApp();
  const plain = await screen.findByRole("option", { name: /Default fake work/ });
  const listed = await screen.findByRole("option", { name: /Listed fake work/ });
  await waitFor(() => expect(mocks.agentsList).toHaveBeenCalled());
  fireEvent.click(plain);
  await waitFor(() => expect(mocks.getTranscript).toHaveBeenCalled());
  expect(loads.listed).toBe(0);

  fireEvent.click(listed);
  expect(
    await screen.findByText(/This agent['’]s history opens by resuming the session/),
  ).toBeInTheDocument();
  expect(loads.listed).toBe(1);
});
