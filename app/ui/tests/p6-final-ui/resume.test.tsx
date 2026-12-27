import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  acpLive,
  defaultRow,
  FOUND_ONE,
  installAgentMocks,
  lastStart,
  listedRow,
} from "../agents-choice/fixtures";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const LISTED_ROW = listedRow(
  FOUND_ONE.id,
  "acp-fake-1",
  "Listed fake\u202Ework",
  "/work/alpha",
  800,
);
const PANEL_LINE = /This agent['’]s history opens by resuming the session/;

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  installAgentMocks();
  mocks.listSessions.mockResolvedValue([
    LISTED_ROW,
    defaultRow("d-fake-1", "Default fake work", "/work/alpha", 700),
  ]);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const openListed = async () => {
  fireEvent.click(await screen.findByRole("option", { name: /Listed fake/ }));
  await screen.findByText(PANEL_LINE);
  return screen.findByRole("button", { name: "Resume" });
};

test("a_recent_listed_session_opens_the_resume_panel", async () => {
  await renderApp();
  fireEvent.click(await screen.findByRole("button", { name: "Open a recent session" }));
  const row = await screen.findByRole("button", { name: /^Listed fake.*work/ });
  expect(row.textContent).toContain("Listed fake<U+202E>work");
  expect(row.textContent).not.toContain("\u202E");
  fireEvent.click(row);
  expect(await screen.findByText(PANEL_LINE)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Resume" })).toBeEnabled();
  expect(mocks.getTranscript).not.toHaveBeenCalled();
});

test("resume_starts_again_when_the_earlier_session_is_closed", async () => {
  mocks.agentList.mockResolvedValue([
    { ...acpLive("k1", "/work/alpha", FOUND_ONE.id, "acp-fake-1"), state: "closed" },
  ]);
  await renderApp();
  fireEvent.click(await openListed());
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  expect(lastStart()).toEqual(
    expect.objectContaining({ resumeId: "acp-fake-1", agentId: FOUND_ONE.id }),
  );
});

test("resume_focuses_a_session_still_loading", async () => {
  mocks.agentList.mockResolvedValue([
    {
      ...live("k1", "/work/alpha", "starting"),
      resumeId: "acp-fake-1",
      agentSessionId: null,
      agentId: FOUND_ONE.id,
    },
    acpLive("k2", "/work/beta", null, "default-fake-2"),
  ]);
  await renderApp();
  const alphaTab = await screen.findByRole("tab", { name: /alpha/ });
  const betaTab = await screen.findByRole("tab", { name: /beta/ });
  fireEvent.click(betaTab);
  await waitFor(() => expect(betaTab).toHaveAttribute("aria-selected", "true"));
  fireEvent.click(await openListed());
  await waitFor(() => expect(alphaTab).toHaveAttribute("aria-selected", "true"));
  expect(mocks.agentStart).not.toHaveBeenCalled();
});

test("live_rows_of_another_agent_show_its_badge", async () => {
  mocks.agentList.mockResolvedValue([
    acpLive("k1", "/work/alpha", FOUND_ONE.id, "acp-fake-1"),
    acpLive("k2", "/work/beta", null, "default-fake-2"),
  ]);
  await renderApp();
  const liveSection = await screen.findByRole("region", { name: "Live sessions" });
  const alpha = await within(liveSection).findByRole("button", { name: /^alpha — / });
  const beta = within(liveSection).getByRole("button", { name: /^beta — / });
  const badge = await within(alpha).findByTitle("Agent");
  expect(badge.tagName).toBe("CODE");
  expect(badge).toHaveTextContent(FOUND_ONE.name);
  expect(within(beta).queryByTitle("Agent")).toBeNull();
});
