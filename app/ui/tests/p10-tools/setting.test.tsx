import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { finished, TOOLS } from "../p9-tools/fixtures";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import { ask, lookups, settle, shows, turnEnd } from "./fake-turns";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

const KEY = "peroun.tools.unfolded";
const LABEL = "Show tool details unfolded";

const renderSettings = async () => {
  const mod = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    ComponentType | undefined
  >;
  const SettingsView = mod.SettingsView ?? mod.default;
  if (!SettingsView) throw new Error("SettingsView is not exported");
  return render(<SettingsView />);
};

const theSwitch = async () => {
  await screen.findAllByText(LABEL);
  return (
    screen.queryByRole("checkbox", { name: LABEL }) ?? screen.getByRole("switch", { name: LABEL })
  );
};

const isOn = (el: HTMLElement) =>
  (el as HTMLInputElement).checked === true || el.getAttribute("aria-checked") === "true";

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Object.defineProperty(Element.prototype, "scrollIntoView", {
    configurable: true,
    writable: true,
    value: vi.fn(),
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("the_setting_unfolds_every_row", async () => {
  const fold = await import("../../src/chat/toolFold");
  expect(fold.unfoldedByDefault()).toBe(false);

  await renderSettings();
  const chat =
    screen.queryByRole("group", { name: "Chat" }) ??
    screen.queryByRole("heading", { name: "Chat" }) ??
    screen.queryByRole("region", { name: "Chat" });
  expect(chat).not.toBeNull();
  const toggle = await theSwitch();
  expect(isOn(toggle)).toBe(false);
  fireEvent.click(toggle);
  expect(isOn(await theSwitch())).toBe(true);
  expect(fold.unfoldedByDefault()).toBe(true);
  expect(localStorage.getItem(KEY)).not.toBeNull();
  cleanup();

  const { ToolCard } = await import("../../src/chat/ToolCard");
  for (const [index, [name, input]] of TOOLS.entries()) {
    const item = finished(name, input, `t-fake-on-${index}`);
    const view = render(<ToolCard item={item} />);
    await settle();
    const where = `${name} (${index})`;
    const header = () => view.container.querySelector<HTMLElement>("[aria-expanded]");
    expect(header(), where).toHaveAttribute("aria-expanded", "true");
    fireEvent.click(header() as HTMLElement);
    await settle();
    expect(header(), where).toHaveAttribute("aria-expanded", "false");
    expect(view.container.textContent, where).not.toContain(item.result?.text);
    view.unmount();
  }

  const bash = finished("Bash", { command: "echo fake-on", description: "Fake on" }, "t-fake-b");
  const one = render(<ToolCard item={bash} />);
  await settle();
  expect(screen.getByText(/FAKE-RESULT-t-fake-b/)).toBeInTheDocument();
  one.unmount();

  const { ChatView } = await import("../../src/chat/ChatView");
  render(<ChatView sessionKey="k-fake-on" title="Fake chat" cwd="/fake/work" />);
  ask("k-fake-on", "fake setting ask");
  lookups("k-fake-on", "on");
  turnEnd("k-fake-on");
  await settle();
  expect(screen.getByRole("button", { name: "3 lookups" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  for (let i = 0; i < 3; i++) expect(shows(`FAKE-OUT-on-${i}`)).toBe(true);
  cleanup();

  fold.setUnfoldedByDefault(false);
  expect(fold.unfoldedByDefault()).toBe(false);
  const off = render(<ToolCard item={finished("Bash", { command: "echo fake-off" }, "t-off")} />);
  await settle();
  expect(off.container.querySelector("[aria-expanded]")).toHaveAttribute("aria-expanded", "false");
  off.unmount();

  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new Error("fake storage failure");
  });
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("fake storage failure");
  });
  vi.resetModules();
  const blocked = await import("../../src/chat/toolFold");
  expect(blocked.unfoldedByDefault()).toBe(false);
  expect(() => blocked.setUnfoldedByDefault(true)).not.toThrow();
});
