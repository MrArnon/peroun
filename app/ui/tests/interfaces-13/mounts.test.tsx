import "@testing-library/jest-dom/vitest";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { body, KEY, renderSettings } from "../p12-settings/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { install13, type NodeState, settle } from "./helpers";

const h = vi.hoisted(() => ({
  props: {} as Record<string, Record<string, unknown>[]>,
  nodePanelLoads: 0,
}));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

function slot(name: string, props: Record<string, unknown>) {
  const seen = h.props[name] ?? [];
  seen.push(props);
  h.props[name] = seen;
  const where = typeof props.where === "string" ? ` ${props.where}` : "";
  return (
    <section data-slot={name} aria-label={`${name}${where}`}>
      {name}
    </section>
  );
}

function KeepAwakeRows(props: Record<string, unknown>) {
  return slot("KeepAwakeRows", props);
}
function QuitGuardRow(props: Record<string, unknown>) {
  return slot("QuitGuardRow", props);
}
function DraftsRow(props: Record<string, unknown>) {
  return slot("DraftsRow", props);
}
function SoundRows(props: Record<string, unknown>) {
  return slot("SoundRows", props);
}
function NodePanel(props: Record<string, unknown>) {
  return slot("NodePanel", props);
}
function AgentSettings() {
  return <button type="button">Fake agent settings</button>;
}

vi.mock("../../src/workspace/settings13/KeepAwakeRows", () => ({
  KeepAwakeRows,
  default: KeepAwakeRows,
}));
vi.mock("../../src/workspace/settings13/QuitGuardRow", () => ({
  QuitGuardRow,
  default: QuitGuardRow,
}));
vi.mock("../../src/workspace/settings13/DraftsRow", () => ({ DraftsRow, default: DraftsRow }));
vi.mock("../../src/workspace/settings13/SoundRows", () => ({ SoundRows, default: SoundRows }));
vi.mock("../../src/workspace/NodePanel", () => {
  h.nodePanelLoads++;
  return { NodePanel, default: NodePanel };
});
vi.mock("../../src/agents/AgentSettings", () => ({ AgentSettings, default: AgentSettings }));

await import("../../src/api");

beforeEach(() => {
  vi.resetModules();
  h.props = {};
  h.nodePanelLoads = 0;
  resetApi();
  install13("endingSoon");
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Element.prototype.scrollIntoView = vi.fn();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const slotIn = (root: HTMLElement, name: string) =>
  root.querySelector<HTMLElement>(`[data-slot="${name}"]`);

const follows = (a: Element, b: Element) =>
  Boolean(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);

const CONTROLS = "input, select, textarea, button, a[href], h4, h5, fieldset, [role='switch']";

const controlsAfter = (root: HTMLElement, el: Element) =>
  [...root.querySelectorAll(CONTROLS)].filter((c) => follows(el, c) && !el.contains(c));

const controlsBefore = (root: HTMLElement, el: Element) =>
  [...root.querySelectorAll(CONTROLS)].filter((c) => follows(c, el) && !c.contains(el));

test("settings_mounts_the_row_slots", async () => {
  localStorage.setItem(KEY, "[]");
  await renderSettings();

  const sessions = body("Sessions");
  const rows = ["KeepAwakeRows", "QuitGuardRow", "DraftsRow"].map((name) => {
    const el = slotIn(sessions, name);
    expect(el, `${name} in Sessions`).not.toBeNull();
    return el as HTMLElement;
  });
  expect(follows(rows[0], rows[1]) && follows(rows[1], rows[2]), "in this order").toBe(true);
  expect(controlsAfter(sessions, rows[2]), "the rows end Sessions").toEqual([]);

  const notifications = body("Notifications");
  const sounds = slotIn(notifications, "SoundRows");
  expect(sounds, "SoundRows in Notifications").not.toBeNull();
  expect(controlsAfter(notifications, sounds as HTMLElement), "the sounds end it").toEqual([]);

  const agents = body("Agents");
  const panel = await waitFor(() => {
    const el = slotIn(agents, "NodePanel");
    expect(el, "NodePanel in Agents").not.toBeNull();
    return el as HTMLElement;
  });
  expect(panel).toHaveAccessibleName("NodePanel settings");
  expect(controlsBefore(agents, panel), "the panel comes first").toEqual([]);
  expect(await screen.findByRole("button", { name: "Fake agent settings" })).toBeInTheDocument();
  for (const name of ["KeepAwakeRows", "QuitGuardRow", "DraftsRow", "SoundRows", "NodePanel"]) {
    expect(document.querySelectorAll(`[data-slot="${name}"]`), name).toHaveLength(1);
  }
});

const renderApp = async () => {
  const { default: App } = (await import("../../src/App")) as { default: ComponentType };
  return render(<App />);
};

test("empty_start_loads_the_panel_only_when_not_ok", async () => {
  const shown: NodeState[] = ["missing", "unreadable", "tooOld", "pastEndOfLife"];
  const quiet: NodeState[] = ["ok", "endingSoon"];
  for (const state of [...quiet, ...shown]) {
    cleanup();
    vi.resetModules();
    h.nodePanelLoads = 0;
    h.props = {};
    resetApi();
    install13(state);
    await renderApp();
    await waitFor(() => expect(mocks.nodeStatus, state).toHaveBeenCalled());
    expect(mocks.nodeStatus.mock.calls[0], state).toEqual([false]);
    if (shown.includes(state)) {
      expect(await screen.findByLabelText("NodePanel start"), state).toBeInTheDocument();
      const props = h.props.NodePanel?.at(-1);
      expect(props?.where, state).toBe("start");
      expect((props?.status as { state?: string } | undefined)?.state, state).toBe(state);
    } else {
      await act(() => settle(150));
      expect(h.nodePanelLoads, `${state}: no NodePanel import requested`).toBe(0);
      expect(screen.queryByLabelText("NodePanel start"), state).toBeNull();
    }
  }
});
