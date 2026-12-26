import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { AgentBadge } from "../../src/agents/AgentBadge";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import {
  acpLive,
  badgeIn,
  expectCodeBadge,
  FOUND_ONE,
  installAgentMocks,
  lastStart,
  push,
  ready,
} from "./fixtures";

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
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const titlesIn = (el: HTMLElement) =>
  [el, ...el.querySelectorAll<HTMLElement>("[title]")]
    .map((e) => e.getAttribute("title"))
    .filter((t): t is string => t !== null);

test("restart_keeps_the_agent", async () => {
  mocks.agentList.mockResolvedValue([acpLive("k1", "/work/alpha", FOUND_ONE.id, "acp-fake-1")]);
  mocks.agentStart.mockResolvedValue("k2");
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", ready("acp-fake-1", "/work/alpha"));
  push("k1", {
    kind: "models",
    models: [
      { value: "fake-big", displayName: "Fake big", description: "", effortLevels: [] },
      { value: "fake-small", displayName: "Fake small", description: "", effortLevels: [] },
    ],
    current: "fake-small",
    effort: null,
  });
  push("k1", { kind: "closed", reason: "agent process exited" });
  fireEvent.click(await screen.findByRole("button", { name: "Restart session" }));
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  expect(lastStart().agentId).toBe(FOUND_ONE.id);
  expect(lastStart().cwd).toBe("/work/alpha");
});

test("status_names_the_agent", async () => {
  mocks.agentList.mockResolvedValue([acpLive("k1", "/work/alpha", FOUND_ONE.id, "acp-fake-1")]);
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  push("k1", ready("acp-fake-1", "/work/alpha"));
  const footer = screen.getByRole("contentinfo");
  await waitFor(() => expect(badgeIn(footer)).not.toBeNull());
  expectCodeBadge(badgeIn(footer), FOUND_ONE.name);
  cleanup();

  mocks.agentList.mockResolvedValue([acpLive("k2", "/work/beta", null, "default-fake-2")]);
  await renderApp();
  await screen.findByRole("tab", { name: /beta/ });
  push("k2", ready("default-fake-2", "/work/beta"));
  await waitFor(() => expect(mocks.agentsList).toHaveBeenCalled());
  expect(badgeIn(screen.getByRole("contentinfo"))).toBeNull();
  expect(screen.getByRole("contentinfo")).not.toHaveTextContent(FOUND_ONE.name);
});

test("tab_tooltip_names_the_agent", async () => {
  mocks.agentList.mockResolvedValue([
    acpLive("k1", "/work/alpha", FOUND_ONE.id, "acp-fake-1"),
    acpLive("k2", "/work/beta", null, "default-fake-2"),
  ]);
  await renderApp();
  const acpTab = await screen.findByRole("tab", { name: /alpha/ });
  const tooltip = /^(\/work\/alpha|alpha) · fake-one --acp$/;
  await waitFor(() => expect(titlesIn(acpTab).some((t) => tooltip.test(t))).toBe(true));
  const plainTab = screen.getByRole("tab", { name: /beta/ });
  expect(titlesIn(plainTab).some((t) => t.includes(" · "))).toBe(false);
});

test("badges_are_code_text", () => {
  const name = '<img src="x" onerror="alert(1)">fake\u202Eagent';
  const { container } = render(<AgentBadge agentId="fake-evil" name={name} />);
  const badge = screen.getByTitle("Agent");
  expectCodeBadge(badge, '<img src="x" onerror="alert(1)">fake<U+202E>agent');
  expect(container.querySelector("img")).toBeNull();
  expect(container.textContent).not.toContain("\u202E");
  cleanup();

  render(<AgentBadge agentId="fake-gone" name={null} />);
  expectCodeBadge(screen.getByTitle("Agent"), "fake-gone");
});
