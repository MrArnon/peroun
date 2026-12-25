import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import ExtensionsView, { type PanelProps } from "../../../src/extensions/ExtensionsView";
import { Announce, LiveRegion } from "../../../src/extensions/parts/announce";
import { useJobs } from "../../../src/extensions/parts/jobs";
import { ReloadBanner } from "../../../src/extensions/plugins/ReloadBanner";
import { resetExtApi } from "./helpers";

vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());

const seen: { jobs: PanelProps["jobs"] | null } = { jobs: null };

vi.mock("../../../src/extensions/plugins/PluginsPanel", () => ({
  PluginsPanel: (p: PanelProps) => {
    seen.jobs = p.jobs;
    return (
      <div>
        <input aria-label="Search plugins" />
        <button type="button">Refresh</button>
        <button type="button" onClick={() => p.jobs.toast("Enabled alpha")}>
          Enable alpha
        </button>
      </div>
    );
  },
}));
vi.mock("../../../src/extensions/mcp/McpPanel", () => ({ McpPanel: () => null }));
vi.mock("../../../src/extensions/marketplaces/MarketplacesPanel", () => ({
  MarketplacesPanel: () => null,
}));

beforeEach(() => {
  resetExtApi();
  seen.jobs = null;
});

afterEach(cleanup);

const renderView = () => render(<ExtensionsView onOpenTerminal={vi.fn()} onLiveStatus={vi.fn()} />);

const region = () => {
  const live = screen
    .getAllByRole("status")
    .filter((el) => el.getAttribute("aria-live") === "polite");
  expect(live).toHaveLength(1);
  return live[0];
};

const jobs = () => {
  if (!seen.jobs) throw new Error("panel not rendered");
  return seen.jobs;
};

test("one_hidden_region_is_mounted_empty_and_carries_each_message", () => {
  renderView();
  const live = region();
  expect(live).toHaveClass("visually-hidden");
  expect(live.textContent).toBe("");

  act(() => jobs().toast("Removed docs", "error"));
  expect(region()).toBe(live);
  expect(live).toHaveTextContent("Removed docs");
  const first = within(live).getByText("Removed docs");

  act(() => jobs().toast("Removed docs", "error"));
  const both = within(live).getAllByText("Removed docs");
  expect(both).toHaveLength(2);
  expect(both).toContain(first);

  const stack = screen.getAllByRole("button", { name: "Dismiss" })[0].closest(".ext-toasts");
  expect(stack).toHaveAttribute("aria-live", "off");
  expect(live).not.toContainElement(screen.getAllByRole("button", { name: "Dismiss" })[0]);
});

test("dismiss_returns_focus_to_the_opener", () => {
  renderView();
  const opener = screen.getByRole("button", { name: "Enable alpha" });
  opener.focus();
  fireEvent.click(opener);
  const dismiss = screen.getByRole("button", { name: "Dismiss" });
  dismiss.focus();
  fireEvent.click(dismiss);
  expect(screen.queryByRole("button", { name: "Dismiss" })).toBeNull();
  expect(opener).toHaveFocus();
  expect(region()).not.toHaveTextContent("Enabled alpha");
});

test("dismiss_without_an_opener_focuses_the_panel_first_control", () => {
  renderView();
  act(() => jobs().toast("Could not read the list", "error"));
  const dismiss = screen.getByRole("button", { name: "Dismiss" });
  dismiss.focus();
  fireEvent.click(dismiss);
  expect(screen.getByRole("textbox", { name: "Search plugins" })).toHaveFocus();
});

test("reload_banner_speaks_through_the_shared_region", () => {
  const announce = vi.fn();
  render(
    <Announce.Provider value={announce}>
      <ReloadBanner jobs={{ run: vi.fn(), toast: vi.fn() }} onDone={vi.fn()} />
    </Announce.Provider>,
  );
  expect(announce).toHaveBeenCalledTimes(1);
  expect(announce).toHaveBeenCalledWith("Open sessions keep their plugins until they reload.");
  const sentence = screen.getByText("Open sessions keep their plugins until they reload.");
  expect(sentence).toHaveAttribute("aria-live", "off");
});

function BannerWithRegion() {
  const { announce, lines } = useJobs();
  return (
    <Announce.Provider value={announce}>
      <ReloadBanner jobs={{ run: vi.fn(), toast: vi.fn() }} onDone={vi.fn()} />
      <LiveRegion lines={lines} />
    </Announce.Provider>
  );
}

test("a banner mounted twice leaves one line in the region", () => {
  render(
    <StrictMode>
      <BannerWithRegion />
    </StrictMode>,
  );
  const live = region();
  expect(
    within(live).getAllByText("Open sessions keep their plugins until they reload."),
  ).toHaveLength(1);
});

test("an info toast that fades while focused hands focus on", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  try {
    renderView();
    const opener = screen.getByRole("button", { name: "Enable alpha" });
    opener.focus();
    fireEvent.click(opener);
    screen.getByRole("button", { name: "Dismiss" }).focus();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(6_100);
    });
    expect(screen.queryByRole("button", { name: "Dismiss" })).toBeNull();
    expect(opener).toHaveFocus();

    opener.blur();
    act(() => jobs().toast("Refreshed"));
    screen.getByRole("button", { name: "Dismiss" }).focus();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(6_100);
    });
    expect(screen.getByRole("textbox", { name: "Search plugins" })).toHaveFocus();
  } finally {
    vi.useRealTimers();
  }
});
