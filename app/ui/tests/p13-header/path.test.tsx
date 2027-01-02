import "@testing-library/jest-dom/vitest";
import { cleanup, render, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";

vi.mock("../../src/api", () => ({
  agentStart: vi.fn(),
  agentPrompt: vi.fn(),
  agentInterrupt: vi.fn(),
  agentSetMode: vi.fn(),
  agentRespond: vi.fn(),
  agentClose: vi.fn(),
  agentList: vi.fn(),
  onAgentEvent: vi.fn(),
}));

beforeEach(() => {
  localStorage.clear();
  vi.mocked(api.agentPrompt).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.agentList).mockReset().mockResolvedValue([]);
  vi.mocked(api.onAgentEvent)
    .mockReset()
    .mockImplementation(() => () => {});
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function header(title: string, cwd: string) {
  const view = render(<ChatView sessionKey="k1" title={title} cwd={cwd} />);
  const el = view.container.querySelector(".chat-header");
  if (!(el instanceof HTMLElement)) throw new Error("no chat header");
  return el;
}

// The path element of the header: its full path is its tooltip.
const pathOf = (el: HTMLElement, full: string) => {
  const found = [...el.querySelectorAll<HTMLElement>("[title]")].filter(
    (node) => node.getAttribute("title") === full,
  );
  expect(found, `one element carries ${full} as its tooltip`).toHaveLength(1);
  return found[0];
};

test("equal_last_segment_is_dropped", () => {
  let el = header("app", "/fake/projects/app");
  let path = pathOf(el, "/fake/projects/app");
  expect(path).toHaveTextContent(/^\/fake\/projects$/);
  expect(within(el).queryByText("/fake/projects/app")).toBeNull();
  cleanup();

  el = header("app", "C:\\fake\\app");
  path = pathOf(el, "C:\\fake\\app");
  expect(path).toHaveTextContent(/^C:\\fake$/);
  expect(within(el).queryByText("C:\\fake\\app")).toBeNull();
});

test("a_root_is_kept", () => {
  let el = header("app", "/app");
  expect(pathOf(el, "/app")).toHaveTextContent(/^\/$/);
  cleanup();

  el = header("app", "C:\\app");
  expect(pathOf(el, "C:\\app")).toHaveTextContent(/^C:\\$/);
});

test("different_name_keeps_the_path", () => {
  let el = header("My chat", "/fake/projects/app");
  expect(pathOf(el, "/fake/projects/app")).toHaveTextContent(/^\/fake\/projects\/app$/);
  cleanup();

  // Compared as shown, case-sensitively.
  el = header("App", "/fake/projects/app");
  expect(within(el).getByText("/fake/projects/app")).toBeInTheDocument();
  cleanup();

  el = header("app", "/fake/projects/app-two");
  expect(within(el).getByText("/fake/projects/app-two")).toBeInTheDocument();
});

test("the_name_has_a_tooltip", () => {
  const el = header("My chat", "/fake/projects/app");
  expect(within(el).getByText("My chat")).toHaveAttribute("title", "My chat");
  cleanup();

  const same = header("app", "/fake/projects/app");
  expect(within(same).getByText("app")).toHaveAttribute("title", "app");
});
