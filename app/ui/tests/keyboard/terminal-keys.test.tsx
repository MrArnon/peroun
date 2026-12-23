import { cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { actionFor, useShortcuts } from "../../src/keyboard";

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));

afterEach(cleanup);

const ctrl = (key: string, code: string) => ({
  key,
  code,
  metaKey: false,
  ctrlKey: true,
  shiftKey: false,
  altKey: false,
});

function Probe({ run }: { run: (a: string) => void }) {
  useShortcuts(run);
  return (
    <div>
      <textarea aria-label="free" />
      {/* Stands in for xterm, whose keydown cancels the Ctrl keys it turns into data. */}
      <textarea
        aria-label="terminal"
        onKeyDown={(e) => {
          e.preventDefault();
          e.stopPropagation();
        }}
      />
      <textarea aria-label="prevented" onKeyDown={(e) => e.preventDefault()} />
    </div>
  );
}

test("consumed_keys_never_act", () => {
  const run = vi.fn();
  const { getByLabelText } = render(<Probe run={run} />);
  for (const label of ["terminal", "prevented"]) {
    for (const [key, code] of [
      ["w", "KeyW"],
      ["k", "KeyK"],
      ["b", "KeyB"],
      ["\\", "Backslash"],
    ]) {
      fireEvent.keyDown(getByLabelText(label), { key, code, ctrlKey: true });
    }
  }
  expect(run).not.toHaveBeenCalled();

  fireEvent.keyDown(getByLabelText("free"), { key: "w", code: "KeyW", ctrlKey: true });
  expect(run).toHaveBeenCalledWith("closeTab");
});

test("physical_keys_cover_other_layouts", () => {
  expect(actionFor(ctrl("ц", "KeyW"), "other")).toBe("closeTab");
  expect(actionFor(ctrl("и", "KeyB"), "other")).toBe("toggleSidebar");
  expect(actionFor(ctrl("&", "Digit1"), "other")).toBe("focusPane1");
  expect(actionFor(ctrl("'", "Digit4"), "other")).toBe("focusPane4");
  expect(actionFor({ ...ctrl("ц", "KeyW"), ctrlKey: false, metaKey: true }, "mac")).toBe(
    "closeTab",
  );
});

test("latin_layouts_keep_their_letters", () => {
  expect(actionFor(ctrl(",", "KeyW"), "other")).toBeNull();
  expect(actionFor(ctrl("w", "Comma"), "other")).toBe("closeTab");
  expect(actionFor(ctrl("5", "Digit5"), "other")).toBeNull();
  expect(actionFor({ ...ctrl("ц", "KeyW"), altKey: true }, "other")).toBeNull();
});
