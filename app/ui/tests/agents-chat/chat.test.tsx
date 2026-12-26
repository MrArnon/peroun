import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { type ChatState, initialChatState, reduce } from "../../src/chat/reducer";
import { listeners, mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/agentsApi", () => ({
  agentsPickProgram: vi.fn(),
  agentsClearProgram: vi.fn(),
  agentsAddCustom: vi.fn(),
  agentsUpdateCustom: vi.fn(),
  agentsRemoveCustom: vi.fn(),
  agentsForget: vi.fn(),
  agentsDescribe: vi.fn(),
}));

await import("../../src/api");

type Action = Parameters<typeof reduce>[1];
type Event = Record<string, unknown>;

const ev = (event: Event) => event as unknown as Action;
const run = (events: Event[], from: ChatState = initialChatState()) =>
  events.reduce<ChatState>((state, event) => reduce(state, ev(event)), from);

let seq = 0;
const push = (sessionKey: string, event: Event) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const ready = (over: Event = {}): Event => ({
  kind: "ready",
  agentSessionId: "fake-agent-session-1",
  model: "",
  permissionMode: "",
  cwd: "/fake/work",
  mcpServers: [],
  slashCommands: [],
  agent: { name: "fake-agent", version: "0.0.1-fake" },
  features: ["images", "agentModes", "options"],
  ...over,
});

const mount = (key: string) => {
  render(<ChatView sessionKey={key} title="Fake chat" cwd="/fake/work" />);
};

const flush = () => act(async () => {});

const DEFAULT_MODES = ["auto", "plan", "acceptEdits", "default", "dontAsk", "bypassPermissions"];

const composerRoot = () => {
  const root = screen.getByRole("textbox", { name: "Message" }).closest(".composer");
  if (!root) throw new Error("no .composer around the message box");
  return root;
};

const shiftTab = (el: HTMLElement) =>
  fireEvent.keyDown(el, { key: "Tab", code: "Tab", shiftKey: true });

const titleOf = (el: Element) =>
  el.getAttribute("title") ?? el.querySelector("[title]")?.getAttribute("title") ?? null;

beforeEach(() => {
  resetApi();
  localStorage.clear();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  for (const name of [
    "agentSetAgentMode",
    "agentSetConfig",
    "agentAuthenticate",
    "agentSetModel",
    "agentSetEffort",
  ]) {
    mocks[name] = vi.fn().mockResolvedValue(undefined);
  }
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

const plan = (contents: string[]): Event => ({
  kind: "plan",
  entries: contents.map((content) => ({ content, priority: "medium", status: "pending" })),
});

test("plans_replace_the_last", async () => {
  const first = run([plan(["First fake step"]), { kind: "notice", text: "fake notice" }]);
  const second = run([plan(["Second fake step", "Third fake step"])], first);
  expect(second.items.map((item) => item.kind)).toEqual(["plan", "notice"]);
  expect(second.items[0]).toMatchObject({
    kind: "plan",
    entries: [{ content: "Second fake step" }, { content: "Third fake step" }],
  });
  const removed = run([plan([])], second);
  expect(removed.items.map((item) => item.kind)).toEqual(["notice"]);

  mount("k-plan");
  push("k-plan", ready());
  push("k-plan", plan(["First fake step"]));
  expect(await screen.findByText("First fake step")).toBeInTheDocument();
  push("k-plan", plan(["Second fake step"]));
  expect(await screen.findByText("Second fake step")).toBeInTheDocument();
  expect(screen.queryByText("First fake step")).toBeNull();
  expect(screen.getAllByRole("heading", { name: "Plan" })).toHaveLength(1);
  push("k-plan", plan([]));
  await waitFor(() => expect(screen.queryByText("Second fake step")).toBeNull());
  expect(screen.queryByRole("heading", { name: "Plan" })).toBeNull();
});

const methods = [
  { id: "fake-browser", name: "Fake browser sign-in", description: null, terminal: false },
  { id: "fake-terminal", name: "Fake terminal sign-in", description: null, terminal: true },
];
const authRequired: Event = { kind: "authRequired", methods };
const SIGNING = "Signing in…";

const signIn = () => screen.getByRole("button", { name: /^Sign in\b/ });
const tryAgain = () => screen.getByRole("button", { name: "Try again" });

test("sign_in_and_try_again_call_the_core", async () => {
  mount("k-auth");
  push("k-auth", authRequired);
  await screen.findByRole("heading", { name: "Sign in to the agent" });
  expect(signIn()).toBeEnabled();
  expect(screen.queryByText(SIGNING)).toBeNull();

  await act(async () => {
    fireEvent.click(signIn());
  });
  expect(mocks.agentAuthenticate).toHaveBeenCalledTimes(1);
  expect(mocks.agentAuthenticate).toHaveBeenCalledWith("k-auth", "fake-browser");
  await flush();
  expect(signIn()).toBeDisabled();
  expect(tryAgain()).toBeDisabled();
  expect(screen.getByText(SIGNING)).toBeInTheDocument();

  push("k-auth", { kind: "notice", text: "Signing in did not finish: fake reason" });
  push("k-auth", authRequired);
  await waitFor(() => expect(signIn()).toBeEnabled());
  expect(tryAgain()).toBeEnabled();
  expect(screen.queryByText(SIGNING)).toBeNull();
  expect(screen.getAllByRole("heading", { name: "Sign in to the agent" })).toHaveLength(1);

  await act(async () => {
    fireEvent.click(tryAgain());
  });
  expect(mocks.agentAuthenticate).toHaveBeenLastCalledWith("k-auth", "");
  await flush();
  expect(signIn()).toBeDisabled();
  expect(tryAgain()).toBeDisabled();
  expect(screen.getByText(SIGNING)).toBeInTheDocument();

  push("k-auth", ready());
  await waitFor(() =>
    expect(screen.queryByRole("heading", { name: "Sign in to the agent" })).toBeNull(),
  );
  expect(screen.queryByText(SIGNING)).toBeNull();
  expect(mocks.agentSetMode).not.toHaveBeenCalled();

  cleanup();
  mocks.agentAuthenticate.mockRejectedValueOnce("Fake sign-in failure");
  mount("k-auth-fail");
  push("k-auth-fail", authRequired);
  await screen.findByRole("heading", { name: "Sign in to the agent" });
  await act(async () => {
    fireEvent.click(signIn());
  });
  expect(mocks.agentAuthenticate).toHaveBeenLastCalledWith("k-auth-fail", "fake-browser");
  expect(await screen.findByText(/Fake sign-in failure/)).toBeInTheDocument();
  await waitFor(() => expect(signIn()).toBeEnabled());
  expect(tryAgain()).toBeEnabled();
  expect(screen.queryByText(SIGNING)).toBeNull();
});

test("agent_output_opens_on_demand", async () => {
  mount("k-out");
  push("k-out", ready());
  push("k-out", {
    kind: "error",
    message: "The agent exited (code 1)",
    output: "fake stderr line <img src=x onerror=alert(1)> fake tail",
  });
  expect(await screen.findByText(/The agent exited \(code 1\)/)).toBeInTheDocument();
  const button = screen.getByRole("button", { name: "Show output" });
  expect(button).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByText(/fake stderr line/)).toBeNull();

  fireEvent.click(button);
  expect(button).toHaveAttribute("aria-expanded", "true");
  const output = await screen.findByText(/fake stderr line/);
  expect(output.closest("pre")).not.toBeNull();
  expect(output.textContent).toContain("<img src=x onerror=alert(1)> fake tail");
  expect(document.querySelector("img")).toBeNull();
  cleanup();

  mount("k-out-none");
  push("k-out-none", ready());
  push("k-out-none", { kind: "error", message: "The agent exited (code 2)" });
  expect(await screen.findByText(/The agent exited \(code 2\)/)).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Show output" })).toBeNull();
});

const agentModes = (over: Event = {}): Event => ({
  kind: "agentModes",
  current: "plan",
  configId: null,
  modes: [
    { id: "plan", name: "Fake planning", description: "Fake plans first" },
    { id: "fake-code", name: "Fake coding", description: "Fake writes code" },
    { id: "fake-ask", name: "Fake asking", description: null },
  ],
  ...over,
});

test("agent_modes_fill_the_mode_menu", async () => {
  const state = run([ready({ permissionMode: "plan" }), agentModes()]);
  expect(state.agentModes).toEqual({
    current: "plan",
    configId: null,
    modes: agentModes().modes,
  });

  mount("k-modes");
  push("k-modes", ready({ permissionMode: "plan" }));
  push("k-modes", agentModes());
  const pill = await screen.findByRole("button", { name: "Mode: Fake planning" });
  expect(DEFAULT_MODES).not.toContain(composerRoot().getAttribute("data-mode"));

  fireEvent.click(pill);
  const menu = screen.getByRole("menu");
  const items = within(menu).getAllByRole("menuitemradio");
  expect(items.map((item) => item.textContent?.trim())).toEqual([
    "Fake planning",
    "Fake coding",
    "Fake asking",
  ]);
  expect(items.map((item) => item.getAttribute("aria-checked"))).toEqual([
    "true",
    "false",
    "false",
  ]);
  expect(titleOf(items[0])).toBe("Fake plans first");
  expect(titleOf(items[1])).toBe("Fake writes code");
  fireEvent.keyDown(menu, { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();

  const box = screen.getByRole("textbox", { name: "Message" });
  box.focus();
  shiftTab(box);
  expect(mocks.agentSetAgentMode).toHaveBeenCalledTimes(1);
  expect(mocks.agentSetAgentMode).toHaveBeenLastCalledWith("k-modes", "fake-code");
  push("k-modes", agentModes({ current: "fake-code" }));
  expect(await screen.findByRole("button", { name: "Mode: Fake coding" })).toBeInTheDocument();
  shiftTab(box);
  expect(mocks.agentSetAgentMode).toHaveBeenLastCalledWith("k-modes", "fake-ask");
  expect(mocks.agentSetMode).not.toHaveBeenCalled();
  cleanup();

  mount("k-no-modes");
  push("k-no-modes", ready({ features: ["images"] }));
  await flush();
  expect(screen.getByRole("textbox", { name: "Message" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /^Mode: / })).toBeNull();
});

test("picking_an_agent_mode_calls_the_core", async () => {
  mount("k-pick");
  push("k-pick", ready({ permissionMode: "plan" }));
  push("k-pick", agentModes());
  fireEvent.click(await screen.findByRole("button", { name: "Mode: Fake planning" }));
  fireEvent.click(screen.getByRole("menuitemradio", { name: /Fake coding/ }));
  expect(mocks.agentSetAgentMode).toHaveBeenCalledTimes(1);
  expect(mocks.agentSetAgentMode).toHaveBeenCalledWith("k-pick", "fake-code");

  push(
    "k-pick",
    agentModes({
      current: "fake-slow",
      configId: "fake-mode-option",
      modes: [
        { id: "fake-slow", name: "Fake slow mode", description: null },
        { id: "fake-fast", name: "Fake fast mode", description: null },
      ],
    }),
  );
  fireEvent.click(await screen.findByRole("button", { name: "Mode: Fake slow mode" }));
  fireEvent.click(screen.getByRole("menuitemradio", { name: /Fake fast mode/ }));
  expect(mocks.agentSetAgentMode).toHaveBeenLastCalledWith("k-pick", "fake-fast");
  expect(mocks.agentSetMode).not.toHaveBeenCalled();
  expect(mocks.agentSetConfig).not.toHaveBeenCalled();
});

test("model_picker_uses_agent_models", async () => {
  mount("k-models");
  push("k-models", ready({ features: ["images", "options"] }));
  push("k-models", {
    kind: "models",
    models: [
      {
        value: "fake-model-a",
        displayName: "Fake model A",
        description: "",
        effortLevels: ["low"],
      },
      { value: "fake-model-b", displayName: "Fake model B", description: "", effortLevels: [] },
    ],
    current: "fake-model-a",
    effort: "low",
  });
  const pill = await screen.findByRole("button", { name: "Model: Fake model A" });
  expect(screen.queryByRole("button", { name: /^Effort:/ })).toBeNull();
  fireEvent.click(pill);
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Fake model B" }));
  expect(mocks.agentSetModel).toHaveBeenCalledWith("k-models", "fake-model-b");
  expect(mocks.agentSetEffort).not.toHaveBeenCalled();
});

const select = (id: string, name: string, category: string | null, values: string[][]) => ({
  type: "select",
  id,
  name,
  description: null,
  category,
  current: values[0][0],
  values: values.map(([value, valueName, description]) => ({
    value,
    name: valueName,
    description: description ?? null,
  })),
});

const options = [
  select("fake-mode-opt", "Fake mode option", "mode", [
    ["fake-m1", "Fake mode one"],
    ["fake-m2", "Fake mode two"],
  ]),
  select("fake-model-one", "Fake model one", "model", [["one-a", "Fake one A"]]),
  select("fake-model-two", "Fake model two", "model", [
    ["two-a", "Fake two A"],
    ["two-b", "Fake two B"],
  ]),
  {
    ...select("fake-speed", "Fake speed", null, [
      ["slow", "Slow fake"],
      ["quick", "Quick fake", "Faster fake"],
    ]),
    description: "How fast the fake goes",
  },
  {
    type: "boolean",
    id: "fake-flag",
    name: "Fake flag",
    description: "Turns the fake flag on",
    category: null,
    current: false,
  },
];

const configOptions: Event = { kind: "configOptions", options };

const modesFromSetMode = agentModes({
  current: "fake-m1",
  configId: null,
  modes: [{ id: "fake-m1", name: "Fake set-mode one", description: null }],
});

async function openOptions() {
  const button = await screen.findByRole("button", { name: "Options" });
  if (!screen.queryByRole("menu")) fireEvent.click(button);
  return { button, menu: screen.getByRole("menu") };
}

const menuItems = (menu: HTMLElement) =>
  Array.from(menu.querySelectorAll<HTMLElement>('[role^="menuitem"]'));

test("options_menu_lists_select_and_boolean_options", async () => {
  expect(run([configOptions]).options).toEqual(options);

  mount("k-opts");
  push("k-opts", ready());
  push("k-opts", modesFromSetMode);
  push("k-opts", configOptions);
  const { button, menu } = await openOptions();

  expect(within(menu).getByRole("group", { name: /Fake mode option/ })).toBeInTheDocument();
  expect(within(menu).queryByRole("group", { name: /Fake model one/ })).toBeNull();
  expect(within(menu).queryByText("Fake one A")).toBeNull();
  const two = within(menu).getByRole("group", { name: /Fake model two/ });
  expect(within(two).getAllByRole("menuitemradio")).toHaveLength(2);
  const speed = within(menu).getByRole("group", { name: /Fake speed/ });
  const radios = within(speed).getAllByRole("menuitemradio");
  expect(radios).toHaveLength(2);
  expect(radios[0]).toHaveAccessibleName(/Slow fake/);
  expect(radios[0]).toHaveAttribute("aria-checked", "true");
  expect(radios[1]).toHaveAccessibleName(/Quick fake/);
  expect(radios[1]).toHaveAttribute("aria-checked", "false");
  const flag = within(menu).getByRole("menuitemcheckbox", { name: /Fake flag/ });
  expect(flag).toHaveAttribute("aria-checked", "false");
  for (const text of ["How fast the fake goes", "Faster fake", "Turns the fake flag on"]) {
    expect(within(menu).getByText(text)).toBeInTheDocument();
  }

  const items = menuItems(menu);
  expect(items.length).toBeGreaterThanOrEqual(7);
  const focused = items.indexOf(document.activeElement as HTMLElement);
  expect(focused).toBeGreaterThanOrEqual(0);
  if (focused < items.length - 1) {
    fireEvent.keyDown(document.activeElement ?? menu, { key: "ArrowDown" });
    expect(document.activeElement).toBe(items[focused + 1]);
  }
  fireEvent.keyDown(document.activeElement ?? menu, { key: "End" });
  expect(document.activeElement).toBe(items[items.length - 1]);
  fireEvent.keyDown(document.activeElement ?? menu, { key: "Home" });
  expect(document.activeElement).toBe(items[0]);
  fireEvent.keyDown(document.activeElement ?? menu, { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(button);

  push("k-opts", agentModes({ current: "fake-m1", configId: "fake-mode-opt", modes: [] }));
  const again = (await openOptions()).menu;
  expect(within(again).queryByRole("group", { name: /Fake mode option/ })).toBeNull();
  expect(within(again).getByRole("group", { name: /Fake model two/ })).toBeInTheDocument();
  expect(within(again).getByRole("group", { name: /Fake speed/ })).toBeInTheDocument();
  expect(mocks.agentSetConfig).not.toHaveBeenCalled();
});

test("option_changes_call_the_core", async () => {
  mount("k-opt-set");
  push("k-opt-set", ready());
  push("k-opt-set", configOptions);
  let { menu } = await openOptions();
  const speed = within(menu).getByRole("group", { name: /Fake speed/ });
  fireEvent.click(within(speed).getByRole("menuitemradio", { name: /Quick fake/ }));
  expect(mocks.agentSetConfig).toHaveBeenCalledTimes(1);
  expect(mocks.agentSetConfig).toHaveBeenCalledWith("k-opt-set", "fake-speed", "quick");

  ({ menu } = await openOptions());
  fireEvent.click(within(menu).getByRole("menuitemcheckbox", { name: /Fake flag/ }));
  expect(mocks.agentSetConfig).toHaveBeenCalledTimes(2);
  expect(mocks.agentSetConfig).toHaveBeenLastCalledWith("k-opt-set", "fake-flag", true);
  expect(mocks.agentSetAgentMode).not.toHaveBeenCalled();
});
