import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import ListedSession from "../../src/agents/ListedSession";
import type { SessionRow } from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";
import { groupSessions } from "../../src/grouping";
import { listeners, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

type Event = Record<string, unknown>;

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

const RLO = "\u202E";
const ESC = "\u001B";

beforeEach(() => resetApi());
afterEach(cleanup);

const expectMarked = (text: string | null | undefined) => {
  expect(text).toContain("<U+202E>");
  expect(text).not.toContain(RLO);
};

test("agent_error_and_output_show_hidden_marks", async () => {
  mount("k-marks");
  push("k-marks", ready());
  push("k-marks", {
    kind: "error",
    message: `Fake exit ${RLO}reason${ESC}[31m`,
    output: `fake line${RLO}one\n${ESC}[32mfake line two\r\nfake three`,
  });
  const button = await screen.findByRole("button", { name: "Show output" });
  const notice = button.closest(".msg-notice") as HTMLElement;
  expectMarked(notice.textContent);
  expect(notice.textContent).toContain("<U+001B>[31m");
  fireEvent.click(button);
  const pre = notice.querySelector("pre") as HTMLElement;
  expectMarked(pre.textContent);
  expect(pre.textContent).not.toContain(ESC);
  expect(pre.textContent).toContain("<U+001B>[32mfake line two\nfake three");
});

test("agent_mode_names_and_tips_show_hidden_marks", async () => {
  mount("k-mode-marks");
  push("k-mode-marks", ready({ permissionMode: "plan" }));
  push("k-mode-marks", {
    kind: "agentModes",
    current: "fake-a",
    configId: null,
    modes: [
      { id: "fake-a", name: `Fake${RLO}one`, description: `Fake${RLO}tip` },
      { id: "fake-b", name: "Fake two", description: null },
    ],
  });
  const pill = await screen.findByRole("button", { name: /^Mode: Fake/ });
  expectMarked(pill.getAttribute("aria-label"));
  fireEvent.click(pill);
  const [first] = within(screen.getByRole("menu")).getAllByRole("menuitemradio");
  expectMarked(first.getAttribute("aria-label"));
  const titled = first.closest("[title]") ?? first.querySelector("[title]");
  expectMarked(titled?.getAttribute("title"));
});

const row = (over: Partial<SessionRow>): SessionRow =>
  ({
    id: "acp:fake-one:s1",
    parentId: null,
    title: "Fake listed",
    cwd: `/fake/${RLO}work`,
    projectCwd: `/fake/${RLO}work`,
    gitBranch: null,
    updatedMs: 1,
    userMessages: 0,
    childCount: 0,
    agent: "fake-one",
    agentSessionId: "s1",
    listed: true,
    ...over,
  }) as SessionRow;

test("listed_session_folder_and_error_show_hidden_marks", async () => {
  render(
    <ListedSession row={row({})} onResume={() => Promise.reject(new Error(`Fake${RLO}fail`))} />,
  );
  const panel = screen.getByRole("region");
  expectMarked(panel.querySelector("dd")?.textContent);
  fireEvent.click(screen.getByRole("button", { name: "Resume" }));
  expectMarked((await screen.findByRole("alert")).textContent);
});

test("folder_group_labels_show_hidden_marks", () => {
  const groups = groupSessions([row({})]);
  expect(groups.length).toBeGreaterThan(0);
  for (const g of groups) expect(g.label).not.toContain(RLO);
  expect(groups.some((g) => g.label.includes("<U+202E>"))).toBe(true);
});
