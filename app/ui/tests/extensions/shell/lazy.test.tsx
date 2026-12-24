import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../../theme/harness";
import { mocks, resetApi } from "../../workspace/helpers";

// Alone in its file: a mocked module is evaluated once per file, so the count is only
// meaningful while nothing before this test has opened the view.
const h = vi.hoisted(() => {
  let open: () => void = () => {};
  const gate = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { imports: 0, gate, release: () => open() };
});

vi.mock("@xterm/xterm", async () => (await import("../../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../../workspace/helpers")).fitMock());
vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());
vi.mock("../../../src/extensions/ExtensionsView", async () => {
  h.imports += 1;
  await h.gate;
  const { createElement, useState } = await import("react");
  function FakeView() {
    const [presses, setPresses] = useState(0);
    return createElement(
      "button",
      { type: "button", onClick: () => setPresses((n) => n + 1) },
      `Pressed ${presses}`,
    );
  }
  return { default: FakeView };
});

const renderApp = async () => {
  const mod = (await import("../../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const activity = () => within(screen.getByRole("navigation", { name: "Activity" }));
const press = (name: string) => fireEvent.click(activity().getByRole("button", { name }));

test("view_loads_lazily", async () => {
  await renderApp();
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  await act(async () => {});
  expect(h.imports).toBe(0);

  press("Settings");
  press("Sessions");
  await act(async () => {});
  expect(h.imports).toBe(0);

  press("Plugins and MCP");
  const sidebar = () => within(screen.getByRole("complementary", { name: "Plugins and MCP" }));
  const loading = await sidebar().findByText("Loading…");
  expect(loading).toHaveAttribute("role", "status");
  await waitFor(() => expect(h.imports).toBe(1));

  await act(async () => {
    h.release();
  });
  const first = await sidebar().findByRole("button", { name: "Pressed 0" });
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
  fireEvent.click(first);
  expect(sidebar().getByRole("button", { name: "Pressed 1" })).toBeInTheDocument();

  press("Sessions");
  expect(screen.getByRole("complementary", { name: "Sessions" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Pressed 1" })).not.toBeInTheDocument();

  press("Plugins and MCP");
  expect(sidebar().getByRole("button", { name: "Pressed 1" })).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
  expect(h.imports).toBe(1);

  press("Plugins and MCP");
  expect(screen.queryByRole("complementary")).not.toBeInTheDocument();
  press("Plugins and MCP");
  expect(await sidebar().findByRole("button", { name: "Pressed 1" })).toBeInTheDocument();
  expect(h.imports).toBe(1);
});
