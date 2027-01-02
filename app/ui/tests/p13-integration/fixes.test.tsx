import "@testing-library/jest-dom/vitest";
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentDescription } from "../../src/agent-types";
import { described } from "../../src/agents/resumeAbility";
import { cancelContinue, scheduleContinue } from "../../src/chat/limitContinue";
import { useActivityReport } from "../../src/workspace/activityReport";
import { setContinues } from "../../src/workspace/continuesList";
import { initialWorkspace, type WorkspaceState } from "../../src/workspace/store";
import { renderSettings } from "../p12-settings/helpers";
import { listedRow, NO_RESUME, QUIT_LINE, record } from "../p13-interrupted/helpers";
import { p13Api, QUIT_GUARD_ROW } from "../p13-quit/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

type Report = { sessions: { key: string; name: string; state: string }[]; quitGuard: boolean };
const reports = (): Report[] => (mocks.activityReport?.mock.calls ?? []).map(([r]) => r as Report);
const last = () => reports().at(-1) as Report;

function Host() {
  useActivityReport(initialWorkspace() as WorkspaceState, (key) => `Fake ${key}`);
  return null;
}

const description = (over: Partial<AgentDescription>): AgentDescription => ({
  protocolVersion: 1,
  name: "fake",
  version: "0.0.0",
  loadSession: false,
  listSessions: true,
  resumeSession: false,
  closeSession: false,
  images: false,
  authMethods: [],
  authStatus: false,
  logout: false,
  ...over,
});

beforeEach(() => {
  resetApi();
  p13Api();
  setContinues([]);
  described.clear();
  localStorage.clear();
  localStorage.setItem("peroun.settingsFolded", "[]");
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  cancelContinue("s-7");
  setContinues([]);
  described.clear();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("the_quit_guard_tick_reports_again_in_this_window", async () => {
  render(<Host />);
  await waitFor(() => expect(reports()).toHaveLength(1));
  expect(last().quitGuard).toBe(true);
  await renderSettings();
  const box = await screen.findByRole("checkbox", { name: QUIT_GUARD_ROW });
  act(() => {
    fireEvent.click(box);
  });
  await waitFor(() => expect(last().quitGuard).toBe(false));
  expect(localStorage.getItem("peroun.quitGuard")).toBe("0");
});

test("a_continue_is_reported_with_its_session_name", async () => {
  render(<Host />);
  await waitFor(() => expect(reports()).toHaveLength(1));
  act(() => scheduleContinue("s-7", Date.now() + 3_600_000, "", "fake-limit"));
  await waitFor(() =>
    expect(last().sessions).toEqual([
      expect.objectContaining({ key: "s-7", name: "Fake s-7", state: "continue" }),
    ]),
  );
});

test("the_resume_panel_follows_the_agents_resume_ability", async () => {
  mocks.interruptedList = vi.fn().mockResolvedValue([record()]);
  const { ListedSessionSlot } = await import("../../src/agents/ListedSessionSlot");
  described.set("fake-agent", description({}));
  const view = render(<ListedSessionSlot row={listedRow()} onResume={() => {}} />);
  await screen.findByText(QUIT_LINE);
  const [resume] = screen.getAllByRole("button", { name: "Resume" });
  expect(resume).toHaveAttribute("aria-disabled", "true");
  expect(resume).toHaveAccessibleDescription(NO_RESUME);

  described.set("fake-agent", description({ resumeSession: true }));
  view.rerender(<ListedSessionSlot row={listedRow()} onResume={() => {}} />);
  const [again] = await screen.findAllByRole("button", { name: "Resume" });
  expect(again).not.toHaveAttribute("aria-disabled");
});

const css: string = readFileSync(
  fileURLToPath(new URL("../../src/App.css", import.meta.url)),
  "utf8",
);

test("the_history_mark_is_styled_with_tokens", async () => {
  const rule = css.match(/\n\.interrupted-mark \{([^}]*)\}/)?.[1];
  expect(rule, "a rule for the mark").toBeDefined();
  const decls = Object.fromEntries(
    (rule as string)
      .split(";")
      .map((d) => d.split(":").map((x) => x.trim()))
      .filter((d) => d.length === 2),
  );
  for (const prop of ["background", "color"]) {
    const token = decls[prop]?.match(/^var\((--[\w-]+)\)$/)?.[1];
    expect(token, `${prop} is a token`).toBeDefined();
    const defined = css.match(new RegExp(`\\n\\s*${token}:`, "g")) ?? [];
    expect(defined.length, `${token} in light and dark`).toBeGreaterThanOrEqual(2);
  }
  expect(decls["font-size"]).toMatch(/^var\(--text-(small|caption)\)$/);

  const { InterruptedMark } = await import("../../src/workspace/interruptedMarks");
  const { setInterrupted } = await import("../../src/workspace/interruptedMarks");
  setInterrupted(() => [record()]);
  render(
    <InterruptedMark
      id="fake-mark"
      agentId="fake-agent"
      folder="/fake/alpha"
      agentSessionId="fake-sid-1"
    />,
  );
  expect(await screen.findByText("Interrupted")).toHaveClass("interrupted-mark");
});
