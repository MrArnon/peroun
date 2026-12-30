import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { TurnFold, useFold } from "../../src/chat/ToolCard";
import { resetApi } from "../workspace/helpers";
import { ask, FOLD, isOpen, push, run, say, settle, UNFOLD } from "./fake-turns";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

let key = "k-fake-edge";
let serial = 0;

async function mount() {
  const { ChatView } = await import("../../src/chat/ChatView");
  serial += 1;
  key = `k-fake-edge-${serial}`;
  render(<ChatView sessionKey={key} title="Fake chat" cwd="/fake/work" />);
  push(key, {
    kind: "ready",
    agentSessionId: `fake-agent-edge-${serial}`,
    model: "fake-model",
    permissionMode: "default",
    cwd: "/fake/work",
    mcpServers: [],
    slashCommands: [],
  });
  await settle();
}

beforeEach(() => {
  vi.resetModules();
  localStorage.clear();
  resetApi();
  Object.defineProperty(Element.prototype, "scrollIntoView", {
    configurable: true,
    writable: true,
    value: vi.fn(),
  });
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("the_turn_button_follows_the_setting_before_any_action", async () => {
  localStorage.setItem("peroun.tools.unfolded", "true");
  await mount();
  ask(key, "fake setting ask");
  run(key, "alpha");
  await settle();
  expect(isOpen("alpha")).toBe(true);
  expect(screen.queryByRole("button", { name: UNFOLD })).toBeNull();

  fireEvent.click((await screen.findAllByRole("button", { name: FOLD }))[0] as HTMLElement);
  await settle();
  expect(isOpen("alpha")).toBe(false);
  expect(screen.getAllByRole("button", { name: UNFOLD }).length).toBeGreaterThan(0);
});

test("the_end_button_keeps_focus_as_rows_arrive", async () => {
  await mount();
  ask(key, "fake focus ask");
  run(key, "alpha", false);
  say(key, "m-fake-focus-1", "FAKE-FOCUS-one");
  await settle();
  const buttons = screen.getAllByRole("button", { name: UNFOLD });
  const end = buttons[buttons.length - 1] as HTMLElement;
  act(() => end.focus());

  say(key, "m-fake-focus-2", "FAKE-FOCUS-two");
  await settle();
  const after = screen.getAllByRole("button", { name: UNFOLD });
  expect(document.activeElement).toBe(after[after.length - 1]);
  expect(document.activeElement).not.toBe(end);
});

function Row() {
  const [open, toggle] = useFold();
  return (
    <button type="button" aria-expanded={open} onClick={toggle}>
      fake row
    </button>
  );
}

let drop = () => {};

function Host() {
  const [turn, setTurn] = useState<{ open: boolean; n: number } | undefined>({ open: true, n: 1 });
  drop = () => setTurn(undefined);
  return (
    <TurnFold.Provider value={turn}>
      <Row />
    </TurnFold.Provider>
  );
}

test("a_row_whose_turn_has_no_action_keeps_its_own_state", () => {
  render(<Host />);
  const row = screen.getByRole("button", { name: "fake row" });
  expect(row.getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(row);
  expect(row.getAttribute("aria-expanded")).toBe("false");
  act(() => drop());
  expect(row.getAttribute("aria-expanded")).toBe("false");
});
