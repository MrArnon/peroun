import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import QuickOpen from "../../src/quickopen/QuickOpen";
import type { QuickOpenProps } from "../../src/quickopen/QuickOpenSlot";
import { cm, forgetEditors, mount, resetMocks } from "../editor/support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

const realPlatform = navigator.platform;
const usePlatform = (value: string) =>
  Object.defineProperty(navigator, "platform", { configurable: true, value });

beforeEach(resetMocks);

afterEach(() => {
  cleanup();
  forgetEditors();
  usePlatform(realPlatform);
});

const wrapButton = () => screen.getByRole("button", { name: "Wrap lines" });

function altKey(key: string, code: string) {
  const event = new KeyboardEvent("keydown", {
    key,
    code,
    altKey: true,
    bubbles: true,
    cancelable: true,
  });
  act(() => {
    cm().contentDOM.dispatchEvent(event);
  });
  return event;
}

test("option_z_on_macos_types_its_character", async () => {
  usePlatform("MacIntel");
  await mount({}, { until: "a\nb\n" });
  const event = altKey("\u03A9", "KeyZ");
  expect(event.defaultPrevented).toBe(false);
  expect(wrapButton()).toHaveAttribute("aria-pressed", "false");
});

test("alt_z_follows_the_letter_not_the_key_position", async () => {
  usePlatform("Linux x86_64");
  await mount({}, { until: "a\nb\n" });
  altKey("w", "KeyZ");
  expect(wrapButton()).toHaveAttribute("aria-pressed", "false");
  altKey("z", "KeyW");
  expect(wrapButton()).toHaveAttribute("aria-pressed", "true");
});

const props = (over: Partial<QuickOpenProps> = {}): QuickOpenProps => ({
  open: true,
  folder: "/fake/repo",
  recent: ["/fake/repo/alpha.ts"],
  openFile: vi.fn(),
  onClose: vi.fn(),
  ...over,
});

test("quick_open_leaves_enter_to_the_input_method_while_composing", () => {
  const p = props();
  render(<QuickOpen {...p} />);
  const field = within(screen.getByRole("dialog", { name: "Quick open" })).getByRole("combobox");
  fireEvent.keyDown(field, { key: "Enter", isComposing: true });
  fireEvent.keyDown(field, { key: "Enter", keyCode: 229 });
  expect(p.openFile).not.toHaveBeenCalled();
  fireEvent.keyDown(field, { key: "Enter" });
  expect(p.openFile).toHaveBeenCalledTimes(1);
});
