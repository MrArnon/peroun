import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import type { FileMatch, FileMatches } from "../../src/api";
import * as api from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";
import { Composer } from "../../src/chat/Composer";

vi.mock("../../src/api");
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: () => Promise.resolve(() => {}) }),
}));

type Props = ComponentProps<typeof Composer>;

const file = (path: string): FileMatch => ({ path, kind: "file" });
const folder = (path: string): FileMatch => ({ path, kind: "folder" });
const answer = (files: FileMatch[], truncated = false): FileMatches => ({
  files,
  truncated,
  repo: true,
});

const LIST = "Files and folders";

type Listener = (p: { sessionKey: string; event: AgentEvent }) => void;

let listener: Listener | null = null;

function mount(cwd: string | null = "/repo") {
  const onSend = vi.fn<(m: unknown) => boolean | undefined>(() => undefined);
  const props = {
    sessionKey: "s-1",
    ...(cwd === null ? {} : { cwd }),
    running: false,
    onSend,
    onInterrupt: vi.fn(),
  } as unknown as Props;
  render(<Composer {...props} />);
  const box = screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
  return { box, onSend };
}

function type(box: HTMLTextAreaElement, text: string) {
  fireEvent.change(box, { target: { value: text } });
}

async function wait(ms: number) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

function deferred() {
  let resolve: (v: FileMatches) => void = () => {};
  const promise = new Promise<FileMatches>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

function picker() {
  return screen.queryByRole("listbox", { name: LIST });
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.mocked(api.workspaceFiles).mockReset();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("typing_at_asks_the_core", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(answer([file("src/alpha.ts")]));
  const { box } = mount();
  type(box, "@");
  await wait(20);
  type(box, "@a");
  await wait(20);
  type(box, "@al");
  await wait(59);
  expect(api.workspaceFiles).not.toHaveBeenCalled();
  await wait(1);
  expect(api.workspaceFiles).toHaveBeenCalledTimes(1);
  expect(api.workspaceFiles).toHaveBeenCalledWith("/repo", "al", 50);
});

test("matches_show_as_options", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(
    answer([file("src/alpha.ts"), file("src/beta.ts"), folder("src")]),
  );
  const { box } = mount();
  type(box, "@a");
  await wait(60);
  const list = screen.getByRole("listbox", { name: LIST });
  expect(within(list).getAllByRole("option")).toHaveLength(3);
  expect(within(list).getByRole("option", { name: /src\/alpha\.ts$/ })).toBeInTheDocument();
  expect(within(list).getByRole("option", { name: /src\/beta\.ts$/ })).toBeInTheDocument();
  expect(within(list).getByRole("option", { name: /src\/$/ })).toBeInTheDocument();
});

test("keys_move_and_insert", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(
    answer([file("src/alpha.ts"), file("src/beta.ts")]),
  );
  const { box, onSend } = mount();
  type(box, "@a");
  await wait(60);
  const options = within(screen.getByRole("listbox", { name: LIST })).getAllByRole("option");
  expect(box).toHaveAttribute("aria-activedescendant", options[0].id);
  fireEvent.keyDown(box, { key: "ArrowDown" });
  expect(box).toHaveAttribute("aria-activedescendant", options[1].id);
  fireEvent.keyDown(box, { key: "ArrowDown" });
  expect(box).toHaveAttribute("aria-activedescendant", options[0].id);
  fireEvent.keyDown(box, { key: "ArrowUp" });
  expect(box).toHaveAttribute("aria-activedescendant", options[1].id);

  fireEvent.keyDown(box, { key: "Enter" });
  expect(box.value).toBe("@src/beta.ts ");
  expect(onSend).not.toHaveBeenCalled();
  expect(picker()).not.toBeInTheDocument();

  type(box, "@al");
  await wait(60);
  expect(picker()).toBeInTheDocument();
  fireEvent.keyDown(box, { key: "Tab" });
  expect(box.value).toBe("@src/alpha.ts ");
  expect(onSend).not.toHaveBeenCalled();
  expect(picker()).not.toBeInTheDocument();
});

test("escape_closes_until_the_token_changes", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(answer([file("src/alpha.ts")]));
  const { box } = mount();
  type(box, "@a");
  await wait(60);
  expect(picker()).toBeInTheDocument();
  fireEvent.keyDown(box, { key: "Escape" });
  expect(picker()).not.toBeInTheDocument();
  await wait(200);
  expect(picker()).not.toBeInTheDocument();
  expect(box.value).toBe("@a");

  type(box, "@al");
  await wait(60);
  expect(picker()).toBeInTheDocument();
});

test("pointer_inserts", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(
    answer([file("src/alpha.ts"), file("src/beta.ts")]),
  );
  const { box } = mount();
  box.focus();
  type(box, "see @b");
  await wait(60);
  const option = within(screen.getByRole("listbox", { name: LIST })).getByRole("option", {
    name: /src\/beta\.ts$/,
  });
  fireEvent.pointerDown(option);
  fireEvent.mouseDown(option);
  fireEvent.pointerUp(option);
  fireEvent.mouseUp(option);
  fireEvent.click(option);
  expect(box.value).toBe("see @src/beta.ts ");
  expect(document.activeElement).toBe(box);
  expect(picker()).not.toBeInTheDocument();
});

test("stale_answers_are_ignored", async () => {
  const forA = deferred();
  const forAl = deferred();
  vi.mocked(api.workspaceFiles)
    .mockReturnValueOnce(forA.promise)
    .mockReturnValueOnce(forAl.promise);
  const { box } = mount();
  type(box, "@a");
  await wait(60);
  type(box, "@al");
  await wait(60);
  expect(api.workspaceFiles).toHaveBeenCalledTimes(2);

  await act(async () => {
    forAl.resolve(answer([file("src/alpha.ts")]));
  });
  await act(async () => {
    forA.resolve(answer([file("old/zeta.ts"), file("old/eta.ts")]));
  });
  const list = screen.getByRole("listbox", { name: LIST });
  expect(within(list).getAllByRole("option")).toHaveLength(1);
  expect(within(list).getByRole("option", { name: /src\/alpha\.ts$/ })).toBeInTheDocument();
  expect(screen.queryByText(/zeta/)).not.toBeInTheDocument();
});

function expectQuiet() {
  expect(picker()).not.toBeInTheDocument();
  expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  for (const line of [...screen.queryAllByRole("status"), ...screen.queryAllByRole("alert")]) {
    expect(line.textContent?.trim()).toBe("");
  }
  expect(screen.queryByText(/more match|could not|failed/i)).not.toBeInTheDocument();
}

test("no_cwd_or_failure_stays_quiet", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(answer([file("src/alpha.ts")]));
  const first = mount(null);
  type(first.box, "@a");
  await wait(200);
  expect(api.workspaceFiles).not.toHaveBeenCalled();
  expectQuiet();
  cleanup();

  vi.mocked(api.workspaceFiles).mockRejectedValue(new Error("boom /fake/secret"));
  const second = mount();
  type(second.box, "@a");
  await wait(200);
  expect(api.workspaceFiles).toHaveBeenCalledWith("/repo", "a", 50);
  expectQuiet();
  expect(screen.queryByText(/boom/)).not.toBeInTheDocument();
});

test("truncated_answer_says_more", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(
    answer([file("src/alpha.ts"), file("src/beta.ts")], true),
  );
  const { box } = mount();
  type(box, "@a");
  await wait(60);
  const list = screen.getByRole("listbox", { name: LIST });
  expect(within(list).getAllByRole("option")).toHaveLength(2);
  const line = screen.getByText("More match; keep typing.");
  expect(line.closest('[role="option"]')).toBeNull();
});

test("combobox_attributes", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(
    answer([file("src/alpha.ts"), file("src/beta.ts")]),
  );
  const { box } = mount();
  type(box, "@a");
  await wait(60);
  const list = screen.getByRole("listbox", { name: LIST });
  const options = within(list).getAllByRole("option");
  expect(box).toHaveAttribute("aria-expanded", "true");
  expect(box).toHaveAttribute("aria-controls", list.id);
  expect(box).toHaveAttribute("aria-activedescendant", options[0].id);
  expect(options[0]).toHaveAttribute("aria-selected", "true");
  fireEvent.keyDown(box, { key: "ArrowDown" });
  expect(box).toHaveAttribute("aria-activedescendant", options[1].id);
  expect(options[1]).toHaveAttribute("aria-selected", "true");
  expect(document.getElementById(options[1].id)).toBe(options[1]);

  fireEvent.keyDown(box, { key: "Escape" });
  expect(box).not.toHaveAttribute("aria-expanded", "true");
});

test("slash_and_mentions_never_both_open", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(answer([file("src/alpha.ts"), folder("src")]));
  vi.mocked(api.agentPrompt).mockResolvedValue(undefined);
  vi.mocked(api.onAgentEvent).mockImplementation((cb: Listener) => {
    listener = cb;
    return () => {
      listener = null;
    };
  });
  render(<ChatView sessionKey="k1" title="Fake chat" cwd="/repo" />);
  const ready: AgentEvent = {
    kind: "ready",
    agentSessionId: "fake-session",
    model: "fake-model",
    permissionMode: "default",
    cwd: "/repo",
    mcpServers: [],
    slashCommands: ["compact", "review"],
  };
  act(() => {
    listener?.({ sessionKey: "k1", event: ready });
  });
  const box = screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
  type(box, "/");
  await wait(200);
  expect(screen.getByRole("listbox", { name: "Slash commands" })).toBeInTheDocument();
  expect(picker()).not.toBeInTheDocument();
  expect(screen.getAllByRole("listbox")).toHaveLength(1);
});

test("paths_are_inert", async () => {
  vi.mocked(api.workspaceFiles).mockResolvedValue(answer([file("<i>x</i>.md")]));
  const { box } = mount();
  type(box, "@x");
  await wait(60);
  const list = screen.getByRole("listbox", { name: LIST });
  expect(within(list).getByRole("option", { name: /<i>x<\/i>\.md$/ })).toBeInTheDocument();
  expect(list.querySelector("i")).toBeNull();
});
