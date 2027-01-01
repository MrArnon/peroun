import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { renderSettings } from "../p12-settings/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import { installPowerMocks } from "./power";

const os = vi.hoisted(() => ({ name: "mac" as "mac" | "windows" | "linux" }));

vi.mock("../../src/ui/platform", () => ({ osName: () => os.name }));
vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

const KEEP = "Keep the computer awake while sessions work";
const DISPLAY = "Let the display sleep";
const LIMITS =
  "A closed lid (unless a Mac is on power with a display attached), a low battery or Sleep still put the computer to sleep.";
const DESKTOP = "Your desktop decides whether the display sleeps.";
const IGNORE = "Some desktops ignore this.";
const NO_INHIBIT = "Keeping awake needs systemd-inhibit, which was not found.";

const has = (text: string) => (_: string, el: Element | null) =>
  el !== null &&
  (el.textContent ?? "").includes(text) &&
  [...el.children].every((child) => !(child.textContent ?? "").includes(text));

beforeEach(() => {
  os.name = "mac";
  resetApi();
  installPowerMocks();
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

test("the_rows_default_on_and_store", async () => {
  await renderSettings();
  const keep = await screen.findByRole("checkbox", { name: KEEP });
  const display = screen.getByRole("checkbox", { name: DISPLAY });
  expect(document.getElementById("keep-awake")).not.toBeNull();
  expect(localStorage.getItem("peroun.keepAwake")).toBeNull();
  expect(keep).toBeChecked();
  expect(display).toBeChecked();
  expect(display).toBeEnabled();
  expect(screen.getByText(has(LIMITS))).toBeInTheDocument();
  expect(screen.queryByText(has(IGNORE))).toBeNull();

  act(() => {
    fireEvent.click(keep);
  });
  expect(localStorage.getItem("peroun.keepAwake")).toBe("0");
  expect(screen.getByRole("checkbox", { name: KEEP })).not.toBeChecked();
  expect(screen.getByRole("checkbox", { name: DISPLAY })).toBeDisabled();

  act(() => {
    fireEvent.click(screen.getByRole("checkbox", { name: KEEP }));
  });
  expect(localStorage.getItem("peroun.keepAwake")).toBe("1");
  const again = screen.getByRole("checkbox", { name: DISPLAY });
  expect(again).toBeEnabled();
  act(() => {
    fireEvent.click(again);
  });
  expect(localStorage.getItem("peroun.keepAwakeDisplaySleep")).toBe("0");
  expect(screen.getByRole("checkbox", { name: DISPLAY })).not.toBeChecked();
});

test("linux_shows_the_desktop_note", async () => {
  os.name = "linux";
  await renderSettings();
  await screen.findByRole("checkbox", { name: KEEP });
  expect(screen.queryByRole("checkbox", { name: DISPLAY })).toBeNull();
  expect(screen.getByText(has(DESKTOP))).toBeInTheDocument();
  expect(screen.getByText(has(LIMITS))).toBeInTheDocument();
  expect(screen.getByText(has(IGNORE))).toBeInTheDocument();
});

test("the_power_note_is_shown", async () => {
  installPowerMocks({ held: false, working: 0, note: NO_INHIBIT });
  os.name = "linux";
  await renderSettings();
  const keep = await screen.findByRole("checkbox", { name: KEEP });
  const note = await screen.findByText(has(NO_INHIBIT));
  expect(
    keep.compareDocumentPosition(note) & Node.DOCUMENT_POSITION_FOLLOWING,
    "the note sits under the rows",
  ).toBeTruthy();
});
