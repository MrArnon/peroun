import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, resetEnvironment } from "../theme/harness";
import { type LiveSession, listeners, live, mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const LAYOUT_KEY = "peroun.workspace.layout";
const REMOVAL_KEY = "peroun.liveRemoval";
const MINUTE = 60_000;

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const seed = async (sessions: [string, string, LiveSession["state"]][]) => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [{ tabs: sessions.map(([k]) => `chat:${k}`), active: `chat:${sessions[0][0]}` }],
      focus: 0,
    }),
  );
  mocks.agentList.mockResolvedValue(sessions.map(([k, name, s]) => live(k, `/work/${name}`, s)));
  await renderApp();
  return screen.findByRole("region", { name: "Live sessions" });
};

const close = (sessionKey: string) =>
  act(() => {
    listeners.agentEvent?.({
      sessionKey,
      event: { kind: "closed", reason: "agent process exited" },
    });
  });

const advance = (ms: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });

const removeButtons = (section: HTMLElement) =>
  within(section).queryAllByRole("button", { name: "Remove from Live" });

const openRemovalSetting = async () => {
  fireEvent.click(
    within(screen.getByRole("navigation", { name: "Activity" })).getByRole("button", {
      name: "Settings",
    }),
  );
  const sidebar = screen.getByRole("complementary", { name: "Settings" });
  return (await within(sidebar).findByRole("combobox", {
    name: "Remove closed sessions from Live after",
  })) as HTMLSelectElement;
};

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  resetEnvironment();
  installMatchMedia(false);
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("remove_button_named_and_visible", async () => {
  const section = await seed([
    ["k1", "alpha", "ready"],
    ["k2", "beta", "running"],
    ["k3", "gamma", "closed"],
  ]);
  await waitFor(() => expect(removeButtons(section)).toHaveLength(3));
  for (const button of removeButtons(section)) {
    expect(button).toHaveAttribute("title", "Remove from Live");
    expect(button).toHaveClass("icon-button");
  }
  expect(screen.queryByRole("button", { name: /^Dismiss/ })).not.toBeInTheDocument();

  fireEvent.click(removeButtons(section)[0]);
  await waitFor(() => expect(removeButtons(section)).toHaveLength(2));
  expect(within(section).queryByLabelText(/alpha/)).not.toBeInTheDocument();
});

test("closed_removed_after_60_minutes", async () => {
  const section = await seed([
    ["k1", "alpha", "ready"],
    ["k2", "beta", "ready"],
  ]);
  await waitFor(() => expect(removeButtons(section)).toHaveLength(2));
  close("k1");
  await waitFor(() => expect(within(section).getByLabelText(/alpha — Closed/)).toBeInTheDocument());

  await advance(59 * MINUTE);
  expect(within(section).getByLabelText(/alpha — Closed/)).toBeInTheDocument();

  await advance(2 * MINUTE);
  await waitFor(() => expect(within(section).queryByLabelText(/alpha/)).not.toBeInTheDocument());
  expect(within(section).getByLabelText(/beta/)).toBeInTheDocument();
});

test("failed_stays_until_seen", async () => {
  const section = await seed([
    ["k1", "alpha", "ready"],
    ["k2", "beta", "ready"],
  ]);
  await waitFor(() => expect(removeButtons(section)).toHaveLength(2));
  close("k2");
  await waitFor(() => expect(section).toHaveTextContent("Failed"));

  await advance(5 * 60 * MINUTE);
  expect(within(section).getByLabelText(/beta/)).toBeInTheDocument();
  expect(section).toHaveTextContent("Failed");

  fireEvent.click(screen.getByRole("tab", { name: /beta/ }));
  await waitFor(() => expect(section).not.toHaveTextContent("Failed"));

  await advance(61 * MINUTE);
  await waitFor(() => expect(within(section).queryByLabelText(/beta/)).not.toBeInTheDocument());
  expect(within(section).getByLabelText(/alpha/)).toBeInTheDocument();
});

test("clear_closed_removes_only_closed", async () => {
  const section = await seed([
    ["k1", "alpha", "ready"],
    ["k2", "beta", "running"],
    ["k3", "gamma", "waiting"],
  ]);
  await waitFor(() => expect(removeButtons(section)).toHaveLength(3));
  close("k1");
  await waitFor(() => expect(within(section).getByLabelText(/alpha — Closed/)).toBeInTheDocument());

  fireEvent.click(within(section).getByRole("button", { name: "Clear closed" }));
  await waitFor(() => expect(within(section).queryByLabelText(/alpha/)).not.toBeInTheDocument());
  expect(within(section).getByLabelText(/beta/)).toBeInTheDocument();
  expect(within(section).getByLabelText(/gamma/)).toBeInTheDocument();
  expect(removeButtons(section)).toHaveLength(2);
});

test("removal_setting_persists", async () => {
  await seed([["k1", "alpha", "ready"]]);
  const select = await openRemovalSetting();
  expect(select.selectedOptions[0]).toHaveTextContent("1 hour");
  expect(
    within(select)
      .getAllByRole("option")
      .map((o) => o.textContent),
  ).toEqual(["15 minutes", "1 hour", "4 hours", "Never"]);

  fireEvent.change(select, {
    target: {
      value: within(select).getByRole("option", { name: "4 hours" }).getAttribute("value"),
    },
  });
  expect(select.selectedOptions[0]).toHaveTextContent("4 hours");
  expect(localStorage.getItem(REMOVAL_KEY)?.replace(/"/g, "")).toBe("240");

  cleanup();
  await renderApp();
  const again = await openRemovalSetting();
  expect(again.selectedOptions[0]).toHaveTextContent("4 hours");
});

test("running_never_removed", async () => {
  localStorage.setItem(REMOVAL_KEY, "15");
  const section = await seed([
    ["k1", "alpha", "running"],
    ["k2", "beta", "waiting"],
    ["k3", "gamma", "ready"],
  ]);
  await waitFor(() => expect(removeButtons(section)).toHaveLength(3));

  await advance(24 * 60 * MINUTE);
  expect(removeButtons(section)).toHaveLength(3);
  expect(within(section).getByLabelText(/alpha/)).toBeInTheDocument();
  expect(within(section).getByLabelText(/beta/)).toBeInTheDocument();
  expect(within(section).getByLabelText(/gamma/)).toBeInTheDocument();
});
