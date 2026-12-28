import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { type ComponentType, createRef, type ReactNode, type Ref } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import type { ShellHandle } from "../../src/workspace/Shell";
import { installMatchMedia, tauri } from "../theme/harness";

const gates = vi.hoisted(() => {
  const gate = () => {
    let open: () => void = () => {};
    const wait = new Promise<void>((resolve) => {
      open = resolve;
    });
    return { wait, open: () => open() };
  };
  return { queue: gate(), question: gate(), diff: gate() };
});

const loads = vi.hoisted(() => ({ explorer: 0, search: 0, quickOpen: 0, languages: 0 }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

vi.mock("../../src/chat/QueueList", async (importOriginal) => {
  await gates.queue.wait;
  return importOriginal();
});
vi.mock("../../src/chat/QuestionCard", async (importOriginal) => {
  await gates.question.wait;
  return importOriginal();
});
vi.mock("../../src/chat/DiffView", async (importOriginal) => {
  await gates.diff.wait;
  return importOriginal();
});

vi.mock("../../src/explorer/ExplorerPanel", () => {
  loads.explorer++;
  const ExplorerPanel = () => <p>Fake explorer panel</p>;
  return { ExplorerPanel, default: ExplorerPanel };
});
vi.mock("../../src/search/SearchPanel", () => {
  loads.search++;
  const SearchPanel = () => <p>Fake search panel</p>;
  return { SearchPanel, default: SearchPanel };
});
vi.mock("../../src/quickopen/QuickOpen", () => {
  loads.quickOpen++;
  const QuickOpen = () => <p>Fake quick open</p>;
  return { QuickOpen, default: QuickOpen };
});
vi.mock("../../src/editor/lsp/LanguageSettings", () => {
  loads.languages++;
  const LanguageSettings = () => <p>Fake language settings</p>;
  return { LanguageSettings, default: LanguageSettings };
});

const KEY = "s-fake-1";

const ready: AgentEvent = {
  kind: "ready",
  agentSessionId: "fake-agent-1",
  model: "fake-model",
  permissionMode: "default",
  cwd: "/fake/work",
  mcpServers: [],
  slashCommands: [],
};

const question: AgentEvent = {
  kind: "questionRequest",
  requestId: "req-fake-2",
  questions: [
    {
      question: "Which fake colour?",
      header: "Colour",
      multiSelect: false,
      options: [
        { label: "Fake red", description: "warm" },
        { label: "Fake blue", description: "cool" },
      ],
    },
  ],
};

const editTool = {
  kind: "tool" as const,
  toolUseId: "t-fake-edit",
  name: "Edit",
  input: {
    file_path: "/fake/work/fake-edit.txt",
    old_string: "keep\nold",
    new_string: "keep\nnew",
  },
  result: null,
};

beforeEach(() => {
  vi.resetModules();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  for (const name of Object.keys(loads) as (keyof typeof loads)[]) loads[name] = 0;
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const tick = () =>
  act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 30));
  });

test("chat_parts_load_lazily", async () => {
  const { ChatView } = await import("../../src/chat/ChatView");
  const { createChatStore } = await import("../../src/chat/sessionStore");
  const { clearQueue } = await import("../../src/chat/queue");
  const store = createChatStore();
  render(<ChatView sessionKey={KEY} title="Fake chat" cwd="/fake/work" store={store} />);
  await act(async () => {});
  act(() => {
    store.dispatch(KEY, ready);
  });

  const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
  const send = async (text: string) => {
    fireEvent.change(box(), { target: { value: text } });
    await act(async () => {
      fireEvent.keyDown(box(), { key: "Enter" });
    });
  };
  await send("fake first message");
  await send("fake queued message");
  expect(screen.getByText("Loading queue…")).toBeInTheDocument();
  expect(screen.queryByText("fake queued message")).not.toBeInTheDocument();
  await act(async () => gates.queue.open());
  expect(await screen.findByText("fake queued message")).toBeInTheDocument();
  expect(screen.queryByText("Loading queue…")).not.toBeInTheDocument();

  act(() => {
    store.dispatch(KEY, question);
  });
  expect(screen.getByText("Loading question…")).toBeInTheDocument();
  expect(screen.queryByText("Fake red")).not.toBeInTheDocument();
  await act(async () => gates.question.open());
  expect(await screen.findByText("Fake red")).toBeInTheDocument();
  expect(screen.getByText("Fake blue")).toBeInTheDocument();
  expect(screen.queryByText("Loading question…")).not.toBeInTheDocument();
  clearQueue(KEY);
  cleanup();

  const { ToolCard } = await import("../../src/chat/ToolCard");
  render(<ToolCard item={editTool} />);
  expect(screen.queryByText("Loading changes…")).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { expanded: false }));
  expect(screen.getByText("Loading changes…")).toBeInTheDocument();
  expect(screen.queryByRole("figure", { name: "Diff" })).not.toBeInTheDocument();
  await act(async () => gates.diff.open());
  expect(await screen.findByRole("figure", { name: "Diff" })).toBeInTheDocument();
  expect(screen.getByText("+ new")).toBeInTheDocument();
  expect(screen.queryByText("Loading changes…")).not.toBeInTheDocument();
});

test("new_slots_are_lazy", async () => {
  const { QuickOpenSlot } = await import("../../src/quickopen/QuickOpenSlot");
  const quick = {
    folder: "/fake/repo",
    recent: ["/fake/repo/src/alpha.ts"],
    openFile: vi.fn(),
    onClose: vi.fn(),
  };
  const closed = render(<QuickOpenSlot open={false} {...quick} />);
  await tick();
  expect(closed.container).toBeEmptyDOMElement();
  expect(loads.quickOpen).toBe(0);
  cleanup();

  render(<QuickOpenSlot open={true} {...quick} />);
  expect(screen.getByText("Loading…")).toBeInTheDocument();
  expect(await screen.findByText("Fake quick open")).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
  cleanup();

  const { ExplorerSlot } = await import("../../src/explorer/ExplorerSlot");
  render(
    <ExplorerSlot
      folder="/fake/repo"
      folders={["/fake/repo", "/fake/other"]}
      onFolder={vi.fn()}
      openFile={vi.fn()}
      epoch={0}
      visible
    />,
  );
  expect(screen.getByText("Loading…")).toBeInTheDocument();
  expect(await screen.findByText("Fake explorer panel")).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
  cleanup();

  const { SearchSlot } = await import("../../src/search/SearchSlot");
  render(<SearchSlot folder="/fake/repo" openFile={vi.fn()} visible />);
  expect(screen.getByText("Loading…")).toBeInTheDocument();
  expect(await screen.findByText("Fake search panel")).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
  cleanup();

  const { LanguageSettingsSlot } = await import("../../src/editor/lsp/LanguageSettingsSlot");
  render(<LanguageSettingsSlot />);
  expect(screen.getByText("Loading…")).toBeInTheDocument();
  expect(await screen.findByText("Fake language settings")).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
});

type ShellLike = ComponentType<
  Record<string, unknown> & { ref?: Ref<ShellHandle>; children?: ReactNode }
>;

const activity = () => within(screen.getByRole("navigation", { name: "Activity" }));

test("shell_shows_a_view_on_request", async () => {
  const mod = (await import("../../src/workspace/Shell")) as unknown as Record<string, unknown>;
  const Shell = (mod.Shell ?? mod.default) as ShellLike;
  const ref = createRef<ShellHandle>();
  const onView = vi.fn();
  render(
    <Shell
      ref={ref}
      sessions={<p>Fake sessions node</p>}
      settings={<p>Fake settings node</p>}
      extensions={<p>Fake extensions node</p>}
      files={<p>Fake files node</p>}
      search={<p>Fake search node</p>}
      problems={0}
      onView={onView}
    >
      <p>Fake main area</p>
    </Shell>,
  );
  expect(ref.current).not.toBeNull();

  act(() => ref.current?.showView("search"));
  const sidebar = screen.getByRole("complementary", { name: "Search" });
  expect(within(sidebar).getByText("Fake search node")).toBeInTheDocument();
  expect(activity().getByRole("button", { name: "Search" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect(onView).toHaveBeenLastCalledWith("search");

  fireEvent.click(activity().getByRole("button", { name: "Search" }));
  expect(screen.queryByRole("complementary")).not.toBeInTheDocument();
  expect(onView).toHaveBeenLastCalledWith(null);
});

test("activity_bar_has_files_and_search", async () => {
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  render(<App />);
  const wanted = ["Sessions", "Files", "Search", "Plugins and MCP", "Settings"];
  const buttons = wanted.map((name) => activity().getByRole("button", { name }));
  const all = activity().getAllByRole("button");
  const places = buttons.map((b) => all.indexOf(b));
  expect(places).toEqual([...places].sort((a, b) => a - b));

  fireEvent.click(activity().getByRole("button", { name: "Files" }));
  const sidebar = screen.getByRole("complementary", { name: "Files" });
  expect(await within(sidebar).findByText("Fake explorer panel")).toBeInTheDocument();
  expect(activity().getByRole("button", { name: "Files" })).toHaveAttribute("aria-pressed", "true");
});
