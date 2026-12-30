import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { type ComponentType, useContext } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { type OpenTerminal, TerminalOpener } from "../../src/workspace/terminalOpener";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";

const h = vi.hoisted(() => ({ seen: [] as unknown[] }));

// Drawn in place of slots the workspace renders inside its own tree; records the opener it reaches.
function SlotProbe() {
  h.seen.push(useContext(TerminalOpener));
  return null;
}

const probe = (name: string) => ({ [name]: SlotProbe, default: SlotProbe });

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/shell/helpers")).createExtApiMock(),
);
vi.mock("../../src/quickopen/QuickOpenSlot", () => probe("QuickOpenSlot"));
vi.mock("../../src/explorer/ExplorerSlot", () => probe("ExplorerSlot"));
vi.mock("../../src/search/SearchSlot", () => probe("SearchSlot"));

const LAYOUT_KEY = "peroun.workspace.layout";

let fallback: OpenTerminal | null = null;
function Outside() {
  fallback = useContext(TerminalOpener);
  return null;
}

beforeEach(() => {
  resetApi();
  h.seen.length = 0;
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  render(<Outside />);
  cleanup();
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

const workspaceOpener = () =>
  waitFor(() => {
    const found = h.seen.find((o) => o !== fallback) as OpenTerminal | undefined;
    expect(found, "a slot inside the workspace reaches its opener").toBeDefined();
    return found as OpenTerminal;
  });

const tab = (name: RegExp) => screen.getByRole("tab", { name });

const focusOn = async (opener: OpenTerminal, ptyId: string) => {
  await act(async () => {
    opener.focus(ptyId);
    await new Promise((r) => setTimeout(r, 30));
  });
};

test("focus_activates_an_open_tab", async () => {
  expect(typeof fallback?.focus, "the default opener has focus").toBe("function");
  expect(fallback?.focus("pty-fake-a")).toBeUndefined();

  const { default: App } = (await import("../../src/App")) as { default: ComponentType };
  mocks.ptyList.mockResolvedValue([
    { id: "pty-fake-a", sessionId: "", exited: null, title: "Install: fake alpha" },
    { id: "pty-fake-b", sessionId: "", exited: null, title: "Install: fake beta" },
  ]);
  render(<App />);
  await screen.findByRole("tab", { name: /Install: fake alpha/ });
  await screen.findByRole("tab", { name: /Install: fake beta/ });
  const opener = await workspaceOpener();
  const count = screen.getAllByRole("tab").length;

  for (const [id, mine, other] of [
    ["pty-fake-a", /Install: fake alpha/, /Install: fake beta/],
    ["pty-fake-b", /Install: fake beta/, /Install: fake alpha/],
    ["pty-fake-a", /Install: fake alpha/, /Install: fake beta/],
  ] as const) {
    await focusOn(opener, id);
    await waitFor(() => expect(tab(mine)).toHaveAttribute("aria-selected", "true"));
    expect(tab(other)).not.toHaveAttribute("aria-selected", "true");
  }

  await focusOn(opener, "pty-fake-unknown");
  expect(tab(/Install: fake alpha/)).toHaveAttribute("aria-selected", "true");
  expect(screen.getAllByRole("tab")).toHaveLength(count);
});

test("focus_activates_an_open_tab: in whichever pane holds it", async () => {
  localStorage.setItem(
    LAYOUT_KEY,
    JSON.stringify({
      panes: [
        { tabs: ["chat:k1"], active: "chat:k1" },
        { tabs: ["chat:k2"], active: "chat:k2" },
      ],
      focus: 1,
    }),
  );
  mocks.agentList.mockResolvedValue([
    live("k1", "/work/fake-left", "ready"),
    live("k2", "/work/fake-right", "ready"),
  ]);
  mocks.ptyList.mockResolvedValue([
    { id: "pty-fake-c", sessionId: "", exited: null, title: "Install: fake gamma" },
  ]);
  const { default: App } = (await import("../../src/App")) as { default: ComponentType };
  render(<App />);
  const gamma = await screen.findByRole("tab", { name: /Install: fake gamma/ });
  const regions = await waitFor(() => {
    const found = screen.getAllByRole("region", { name: /^Pane \d$/ });
    expect(found).toHaveLength(2);
    return found;
  });
  const holder = regions.find((r) => r.contains(gamma)) as HTMLElement;
  const elsewhere = regions.find((r) => r !== holder) as HTMLElement;
  const chat = within(holder)
    .getAllByRole("tab")
    .find((t) => !/fake gamma/.test(t.textContent ?? "")) as HTMLElement;
  fireEvent.click(chat);
  await waitFor(() => expect(chat).toHaveAttribute("aria-selected", "true"));
  fireEvent.click(within(elsewhere).getAllByRole("tab")[0] as HTMLElement);

  const opener = await workspaceOpener();
  await focusOn(opener, "pty-fake-c");
  await waitFor(() =>
    expect(screen.getByRole("tab", { name: /Install: fake gamma/ })).toHaveAttribute(
      "aria-selected",
      "true",
    ),
  );
  expect(within(holder).getByRole("tab", { name: /Install: fake gamma/ })).toBeInTheDocument();
});
