import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { clearPendingAttachments } from "../../src/chat/attachments/pending";
import { ChatView } from "../../src/chat/ChatView";
import { initialChatState, reduce } from "../../src/chat/reducer";
import { listeners, mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async () => () => {} }),
}));

await import("../../src/api");

type Event = Record<string, unknown>;

const REWIND = "Rewind files to here";
const FORK = "Fork from here";
const FORK_REWIND = "Fork and rewind files";
const STRIP = /^\d+ tasks? (running|finished)$/;
const NO_IMAGES = "This agent does not take images";
const ALL = [
  "images",
  "agentModes",
  "options",
  "rewind",
  "fork",
  "mcp",
  "plugins",
  "tasks",
  "effort",
];

let seq = 0;
const push = (sessionKey: string, event: Event) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const ready = (features?: string[]): Event => ({
  kind: "ready",
  agentSessionId: "fake-agent-session-1",
  model: "fake-model-a",
  permissionMode: "default",
  cwd: "/fake/work",
  mcpServers: [{ name: "fake-mcp-one", status: "failed" }],
  slashCommands: [],
  ...(features ? { features } : {}),
});

const task = {
  taskId: "task-fake-1",
  status: "running",
  description: "Fake build",
  kind: "shell",
  subagentType: null,
  toolUseId: null,
  backgrounded: false,
  lastToolName: null,
  summary: null,
  tokens: null,
  toolUses: null,
  durationMs: null,
};

const models: Event = {
  kind: "models",
  models: [
    {
      value: "fake-model-a",
      displayName: "Fake model A",
      description: "",
      effortLevels: ["low", "high"],
    },
  ],
  current: "fake-model-a",
  effort: "high",
};

const image = {
  id: "att-fake-image",
  kind: "image",
  name: "fake.png",
  path: null,
  mediaType: "image/png",
  bytes: 4,
  width: 1,
  height: 1,
  previewDataUrl: null,
};

function setUp(key: string, features?: string[]) {
  render(<ChatView sessionKey={key} title="Fake chat" cwd="/fake/work" />);
  push(key, ready(features));
  push(key, { kind: "userPrompt", text: "fake question", uuid: "uuid-fake-0001" });
  push(key, { kind: "turnEnd", isError: false, durationMs: 1 });
  push(key, { kind: "task", task });
  push(key, models);
}

function actionNames() {
  const button = screen.queryByRole("button", { name: "Message actions" });
  if (!button) return [];
  fireEvent.click(button);
  const menu = screen.getByRole("menu");
  const names = within(menu)
    .queryAllByRole("menuitem")
    .map((item) => item.textContent?.trim());
  fireEvent.keyDown(menu, { key: "Escape" });
  return names;
}

const MCP = /\bMCP\b|fake-mcp-one/i;

// The context bar lives in the composer; a notice in the message list is not the status.
const mcpMarks = () =>
  Array.from(
    screen.getByRole("textbox", { name: "Message" }).closest(".composer")?.querySelectorAll("*") ??
      [],
  ).filter(
    (el) =>
      (el.children.length === 0 && MCP.test(el.textContent ?? "")) ||
      MCP.test(el.getAttribute("aria-label") ?? "") ||
      MCP.test(el.getAttribute("title") ?? ""),
  ).length;

async function pasteImage() {
  const box = screen.getByRole("textbox", { name: "Message" });
  const file = new File([new Uint8Array([1, 2, 3, 4])], "fake.png", { type: "image/png" });
  await act(async () => {
    fireEvent.paste(box, {
      clipboardData: {
        files: [file],
        items: [],
        types: ["Files"],
        getData: () => "",
      },
    });
  });
}

beforeEach(() => {
  resetApi();
  localStorage.clear();
  for (const key of ["k-acp", "k-none", "k-default", "k-all"]) clearPendingAttachments(key);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  mocks.agentRewindFiles = vi.fn().mockResolvedValue({ outcome: "cancelled" });
  mocks.agentFork = vi.fn().mockResolvedValue({ outcome: "cancelled" });
  mocks.agentSetModel = vi.fn().mockResolvedValue(undefined);
  mocks.agentSetEffort = vi.fn().mockResolvedValue(undefined);
  mocks.attachmentAddImage = vi.fn().mockResolvedValue(image);
  mocks.attachmentPick = vi.fn().mockResolvedValue([]);
  mocks.attachmentAddPaths = vi.fn().mockResolvedValue([]);
  mocks.attachmentRemove = vi.fn().mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("features_hide_unsupported_actions", async () => {
  expect(reduce(initialChatState(), ready(["images"]) as never).features).toEqual(["images"]);

  setUp("k-acp", ["images"]);
  expect(await screen.findByText("fake question")).toBeInTheDocument();
  const names = actionNames();
  for (const name of [REWIND, FORK, FORK_REWIND]) expect(names).not.toContain(name);
  expect(mcpMarks()).toBe(0);
  expect(screen.queryByRole("button", { name: STRIP })).toBeNull();
  expect(screen.getByRole("button", { name: "Model: Fake model A" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /^Effort:/ })).toBeNull();
  await pasteImage();
  await waitFor(() => expect(mocks.attachmentAddImage).toHaveBeenCalledTimes(1));
  expect(screen.queryByText(NO_IMAGES)).toBeNull();
  cleanup();

  setUp("k-none", []);
  expect(await screen.findByText("fake question")).toBeInTheDocument();
  await pasteImage();
  expect((await screen.findAllByText(NO_IMAGES)).length).toBeGreaterThan(0);
  expect(mocks.attachmentAddImage).toHaveBeenCalledTimes(1);
});

test("ready_without_features_keeps_everything", async () => {
  const state = reduce(initialChatState(), ready() as never);
  expect(state.features).toBeNull();
  expect(state.agent).toBeNull();

  setUp("k-all", ALL);
  expect(await screen.findByText("fake question")).toBeInTheDocument();
  const withAll = mcpMarks();
  cleanup();

  setUp("k-default");
  expect(await screen.findByText("fake question")).toBeInTheDocument();
  await screen.findByRole("button", { name: "Message actions" });
  expect(actionNames()).toEqual([REWIND, FORK, FORK_REWIND]);
  expect(mcpMarks()).toBe(withAll);
  expect(screen.getByRole("button", { name: STRIP })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Effort: High" })).toBeInTheDocument();
  await pasteImage();
  await waitFor(() => expect(mocks.attachmentAddImage).toHaveBeenCalledTimes(1));
  expect(screen.queryByText(NO_IMAGES)).toBeNull();
});
