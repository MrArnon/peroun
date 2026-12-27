import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  acpLive,
  FOUND_ONE,
  installAgentMocks,
  lastStart,
  push,
  ready,
} from "../agents-choice/fixtures";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

const RESTART = "Restart session";
const BUSY = "Stop the agent first";

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const openSession = (over: Record<string, unknown> = {}) => ({
  ...live("k1", "/work/alpha", "ready"),
  agentSessionId: "agent-1",
  profileId: "fake-profile-1",
  permissionMode: "plan",
  model: "fake-model-big",
  ...over,
});

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  installAgentMocks();
  mocks.profilesList.mockResolvedValue([
    { id: "inherit", name: "Use my settings" },
    { id: "fake-profile-1", name: "Fake profile" },
  ]);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const liveRow = (folder: string) =>
  screen.findByRole("button", { name: new RegExp(`^${folder} — `) });

const menuOn = async (target: HTMLElement) => {
  fireEvent.contextMenu(target, { clientX: 40, clientY: 60 });
  return screen.findByRole("menu");
};

const closeMenu = async (menu: HTMLElement) => {
  const active = document.activeElement;
  fireEvent.keyDown(active instanceof HTMLElement && menu.contains(active) ? active : menu, {
    key: "Escape",
  });
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
};

const restartItem = (menu: HTMLElement) => within(menu).queryByRole("menuitem", { name: RESTART });

const isDisabled = (el: HTMLElement) =>
  el.hasAttribute("disabled") || el.getAttribute("aria-disabled") === "true";

const says = (el: HTMLElement, menu: HTMLElement, line: string) => {
  const described = el.getAttribute("aria-describedby");
  const description = described
    ? described
        .split(/\s+/)
        .map((id) => document.getElementById(id)?.textContent ?? "")
        .join(" ")
    : "";
  return (
    description.includes(line) ||
    (el.getAttribute("title") ?? "").includes(line) ||
    (menu.textContent ?? "").includes(line)
  );
};

test("restart_session_in_the_menu", async () => {
  mocks.agentList.mockResolvedValue([
    openSession(),
    acpLive("k9", "/work/beta", FOUND_ONE.id, "acp-live-1"),
  ]);
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", ready("agent-1", "/work/alpha"));

  const plain = await menuOn(await liveRow("alpha"));
  const item = restartItem(plain);
  expect(item).not.toBeNull();
  expect(isDisabled(item as HTMLElement)).toBe(false);
  await closeMenu(plain);

  const acp = await menuOn(await liveRow("beta"));
  expect(restartItem(acp)).toBeNull();
  await closeMenu(acp);
  expect(mocks.agentClose).not.toHaveBeenCalled();
  expect(mocks.agentStart).not.toHaveBeenCalled();
});

test("restart_is_disabled_during_a_turn", async () => {
  mocks.agentList.mockResolvedValue([openSession()]);
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", ready("agent-1", "/work/alpha"));
  push("k1", { kind: "userPrompt", text: "fake work in progress" });

  const menu = await menuOn(await liveRow("alpha"));
  const item = restartItem(menu) as HTMLElement;
  expect(item).not.toBeNull();
  expect(isDisabled(item)).toBe(true);
  expect(says(item, menu, BUSY)).toBe(true);
  fireEvent.click(item);
  await new Promise((r) => setTimeout(r, 100));
  expect(mocks.agentClose).not.toHaveBeenCalled();
  expect(mocks.agentStart).not.toHaveBeenCalled();
  if (screen.queryByRole("menu")) await closeMenu(screen.getByRole("menu"));

  push("k1", { kind: "turnEnd", isError: false, durationMs: 5 });
  const after = await menuOn(await liveRow("alpha"));
  await waitFor(() => expect(isDisabled(restartItem(after) as HTMLElement)).toBe(false));
  await closeMenu(after);
});

test("restart_resumes_by_id_in_the_same_tab", async () => {
  mocks.agentList.mockResolvedValue([openSession()]);
  mocks.agentStart.mockResolvedValue("k2");
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", { ...ready("agent-1", "/work/alpha"), permissionMode: "plan" });
  push("k1", {
    kind: "assistantMessage",
    messageId: "fake-m-1",
    blocks: [{ type: "text", text: "Fake answer before the restart" }],
  });
  await screen.findByText("Fake answer before the restart");
  const tabsBefore = screen.getAllByRole("tab").length;

  const menu = await menuOn(await liveRow("alpha"));
  fireEvent.click(restartItem(menu) as HTMLElement);

  await waitFor(() => expect(mocks.agentClose).toHaveBeenCalledWith("k1"));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  expect(mocks.agentClose.mock.invocationCallOrder[0]).toBeLessThan(
    mocks.agentStart.mock.invocationCallOrder[0],
  );
  const start = lastStart();
  expect(start).toMatchObject({
    cwd: "/work/alpha",
    resumeId: "agent-1",
    profileId: "fake-profile-1",
    permissionMode: "plan",
  });
  expect(start.model == null).toBe(true);

  expect(await screen.findByText("Session restarted")).toBeInTheDocument();
  expect(screen.getByText("Fake answer before the restart")).toBeInTheDocument();
  expect(screen.getAllByRole("tab")).toHaveLength(tabsBefore);
  const tab = screen.getByRole("tab", { name: /alpha/ });
  expect(tab).toHaveAttribute("aria-selected", "true");
});
