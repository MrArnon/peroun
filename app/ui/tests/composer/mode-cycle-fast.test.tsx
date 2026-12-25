import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { Composer } from "../../src/chat/Composer";

vi.mock("../../src/api");

type Props = ComponentProps<typeof Composer>;

const base = (onSetMode: (m: string) => void, mode: string, modeNote?: string) =>
  ({
    sessionKey: "s-fast",
    running: false,
    onSend: vi.fn(),
    onInterrupt: vi.fn(),
    mode,
    modeNote,
    onSetMode,
  }) as unknown as Props;

const shiftTab = () =>
  fireEvent.keyDown(screen.getByRole("textbox", { name: "Message" }), {
    key: "Tab",
    code: "Tab",
    shiftKey: true,
  });

afterEach(cleanup);

test("fast_presses_cycle_from_the_mode_asked_for", () => {
  const onSetMode = vi.fn();
  const { rerender } = render(<Composer {...base(onSetMode, "auto")} />);
  shiftTab();
  shiftTab();
  expect(onSetMode.mock.calls.map((c) => c[0])).toEqual(["plan", "acceptEdits"]);

  rerender(<Composer {...base(onSetMode, "acceptEdits")} />);
  shiftTab();
  expect(onSetMode).toHaveBeenLastCalledWith("default");
});

test("a_refused_mode_cycles_from_the_one_in_force", () => {
  const onSetMode = vi.fn();
  const { rerender } = render(<Composer {...base(onSetMode, "auto")} />);
  shiftTab();
  rerender(<Composer {...base(onSetMode, "auto", "Plan is not available")} />);
  shiftTab();
  expect(onSetMode.mock.calls.map((c) => c[0])).toEqual(["plan", "plan"]);
});
