import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../workspace/helpers";
import {
  ask,
  FOLD,
  finish,
  follows,
  isOpen,
  lookups,
  push,
  rowToggle,
  run,
  say,
  settle,
  shows,
  turnEnd,
  UNFOLD,
} from "./fake-turns";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

let key = "k-fake-turn";
let serial = 0;

async function mount() {
  const { ChatView } = await import("../../src/chat/ChatView");
  serial += 1;
  key = `k-fake-turn-${serial}`;
  render(<ChatView sessionKey={key} title="Fake chat" cwd="/fake/work" />);
  push(key, {
    kind: "ready",
    agentSessionId: `fake-agent-session-${serial}`,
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

const userLine = (text: string) => screen.getByText(text);

test("turn_action_unfolds_and_folds_its_turn", async () => {
  await mount();
  ask(key, "fake first ask");
  run(key, "alpha");
  say(key, "m-fake-say-1", "FAKE-SAY-one");
  run(key, "beta");
  turnEnd(key);
  ask(key, "fake second ask");
  run(key, "gamma");
  turnEnd(key);
  await settle();

  expect(isOpen("alpha")).toBe(false);
  expect(isOpen("beta")).toBe(false);
  expect(isOpen("gamma")).toBe(false);
  expect(shows("FAKE-OUT-alpha")).toBe(false);

  const second = userLine("fake second ask");
  const unfolds = await screen.findAllByRole("button", { name: UNFOLD });
  const firstTurn = unfolds.filter((b) => follows(b, second));
  const secondTurn = unfolds.filter((b) => follows(second, b));
  expect(firstTurn.length).toBeGreaterThan(0);
  expect(secondTurn.length).toBeGreaterThan(0);
  expect(screen.queryByRole("button", { name: FOLD })).toBeNull();

  fireEvent.click(firstTurn[0] as HTMLElement);
  await settle();
  expect(isOpen("alpha")).toBe(true);
  expect(isOpen("beta")).toBe(true);
  expect(shows("FAKE-OUT-alpha")).toBe(true);
  expect(shows("FAKE-OUT-beta")).toBe(true);
  expect(isOpen("gamma")).toBe(false);
  expect(shows("FAKE-OUT-gamma")).toBe(false);

  const folds = screen.getAllByRole("button", { name: FOLD });
  expect(folds.length).toBe(firstTurn.length);
  for (const b of folds) expect(follows(b, userLine("fake second ask"))).toBe(true);
  for (const b of screen.getAllByRole("button", { name: UNFOLD })) {
    expect(follows(userLine("fake second ask"), b)).toBe(true);
  }

  fireEvent.click(rowToggle("alpha"));
  await settle();
  expect(isOpen("alpha")).toBe(false);
  expect(isOpen("beta")).toBe(true);
  say(key, "m-fake-say-2", "FAKE-SAY-two");
  await settle();
  expect(isOpen("alpha")).toBe(false);
  expect(isOpen("beta")).toBe(true);

  fireEvent.click(screen.getAllByRole("button", { name: FOLD })[0] as HTMLElement);
  await settle();
  expect(isOpen("alpha")).toBe(false);
  expect(isOpen("beta")).toBe(false);
  expect(shows("FAKE-OUT-beta")).toBe(false);
  expect(screen.queryByRole("button", { name: FOLD })).toBeNull();

  fireEvent.click(rowToggle("beta"));
  await settle();
  expect(isOpen("beta")).toBe(true);
  const again = screen
    .getAllByRole("button", { name: UNFOLD })
    .filter((b) => follows(b, userLine("fake second ask")));
  fireEvent.click(again[again.length - 1] as HTMLElement);
  await settle();
  expect(isOpen("alpha")).toBe(true);
  expect(isOpen("beta")).toBe(true);
  expect(isOpen("gamma")).toBe(false);
});

test("a_running_turn_has_the_action_at_its_first_row", async () => {
  await mount();
  ask(key, "fake running ask");
  run(key, "alpha", false);
  await settle();

  const ask1 = userLine("fake running ask");
  const [first] = await screen.findAllByRole("button", { name: UNFOLD });
  expect(follows(ask1, first as HTMLElement)).toBe(true);

  finish(key, "alpha");
  say(key, "m-fake-later", "FAKE-LATER-text");
  run(key, "beta", false);
  await settle();
  const later = screen.getByText(/FAKE-LATER-text/);
  const actions = screen.getAllByRole("button", { name: UNFOLD });
  expect(follows(actions[0] as HTMLElement, later)).toBe(true);
  expect(follows(ask1, actions[0] as HTMLElement)).toBe(true);

  fireEvent.click(actions[0] as HTMLElement);
  await settle();
  expect(isOpen("alpha")).toBe(true);
  expect(shows("FAKE-OUT-alpha")).toBe(true);
  expect(isOpen("beta")).toBe(true);

  say(key, "m-fake-later-2", "FAKE-LATER-two");
  run(key, "delta", false);
  await settle();
  expect(isOpen("delta")).toBe(true);
  finish(key, "delta");
  await settle();
  expect(isOpen("delta")).toBe(true);
  expect(shows("FAKE-OUT-delta")).toBe(true);
  expect(screen.getAllByRole("button", { name: FOLD }).length).toBeGreaterThan(0);
});

test("groups_follow_the_turn_action", async () => {
  await mount();
  ask(key, "fake lookup ask");
  lookups(key, "look");
  turnEnd(key);
  await settle();

  const group = () => screen.getByRole("button", { name: "3 lookups" });
  expect(group()).toHaveAttribute("aria-expanded", "false");
  for (let i = 0; i < 3; i++) expect(shows(`FAKE-OUT-look-${i}`)).toBe(false);

  const [unfold] = await screen.findAllByRole("button", { name: UNFOLD });
  fireEvent.click(unfold as HTMLElement);
  await settle();
  expect(group()).toHaveAttribute("aria-expanded", "true");
  for (let i = 0; i < 3; i++) expect(shows(`FAKE-OUT-look-${i}`)).toBe(true);

  fireEvent.click(group());
  await settle();
  expect(group()).toHaveAttribute("aria-expanded", "false");

  const [fold] = screen.getAllByRole("button", { name: FOLD });
  fireEvent.click(fold as HTMLElement);
  await settle();
  expect(group()).toHaveAttribute("aria-expanded", "false");
  for (let i = 0; i < 3; i++) expect(shows(`FAKE-OUT-look-${i}`)).toBe(false);

  const [unfoldAgain] = screen.getAllByRole("button", { name: UNFOLD });
  fireEvent.click(unfoldAgain as HTMLElement);
  await settle();
  expect(group()).toHaveAttribute("aria-expanded", "true");
  for (let i = 0; i < 3; i++) expect(shows(`FAKE-OUT-look-${i}`)).toBe(true);
});

test("permission_cards_unchanged", async () => {
  await mount();
  ask(key, "fake permission ask");
  push(key, {
    kind: "permissionRequest",
    requestId: "r-fake-perm-1",
    toolName: "Write",
    input: { file_path: "/fake/work/fake-new.txt", content: "fake first\nfake second" },
    canAllowAlways: true,
  });
  await settle();
  const diff = await screen.findByRole("figure", { name: "Diff" });
  expect(within(diff).getByText("+ fake first")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Allow once" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: UNFOLD })).toBeNull();
  expect(screen.queryByRole("button", { name: FOLD })).toBeNull();

  run(key, "alpha");
  push(key, {
    kind: "permissionRequest",
    requestId: "r-fake-perm-2",
    toolName: "Write",
    input: { file_path: "/fake/work/fake-other.txt", content: "fake third" },
    canAllowAlways: true,
  });
  await settle();
  const figures = () => screen.getAllByRole("figure", { name: "Diff" });
  await screen.findByText("+ fake third");
  const before = figures().length;
  const allows = screen.getAllByRole("button", { name: "Allow once" }).length;
  expect(allows).toBeGreaterThan(0);

  const [unfold] = await screen.findAllByRole("button", { name: UNFOLD });
  fireEvent.click(unfold as HTMLElement);
  await settle();
  expect(isOpen("alpha")).toBe(true);
  expect(screen.getAllByRole("button", { name: "Allow once" })).toHaveLength(allows);
  expect(screen.getByText("+ fake first")).toBeInTheDocument();
  expect(screen.getByText("+ fake third")).toBeInTheDocument();

  const [fold] = screen.getAllByRole("button", { name: FOLD });
  fireEvent.click(fold as HTMLElement);
  await settle();
  expect(isOpen("alpha")).toBe(false);
  expect(screen.getAllByRole("button", { name: "Allow once" })).toHaveLength(allows);
  expect(screen.getByText("+ fake first")).toBeInTheDocument();
  expect(screen.getByText("+ fake third")).toBeInTheDocument();
  expect(figures()).toHaveLength(before);
});
