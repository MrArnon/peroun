import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import * as api from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";
import { PermissionCard } from "../../src/chat/PermissionCard";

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

type Listener = (p: { sessionKey: string; event: AgentEvent }) => void;

let listener: Listener | null = null;
let sessionKey = "k-fake";

const push = (event: AgentEvent) => {
  act(() => {
    listener?.({ sessionKey, event });
  });
};

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 50)));

beforeEach(() => {
  listener = null;
  sessionKey = "k-fake";
  vi.mocked(api.onAgentEvent)
    .mockReset()
    .mockImplementation((cb: Listener) => {
      listener = cb;
      return () => {
        listener = null;
      };
    });
});

afterEach(cleanup);

test("permission_cards_keep_their_diff", async () => {
  render(
    <PermissionCard
      event={{
        kind: "permissionRequest",
        requestId: "r-fake-1",
        toolName: "Write",
        input: { file_path: "/fake/work/fake-new.txt", content: "fake first\nfake second" },
        canAllowAlways: true,
      }}
      status="pending"
      summary={null}
      onRespond={vi.fn()}
    />,
  );
  const diff = await screen.findByRole("figure", { name: "Diff" });
  expect(within(diff).getByText("+ fake first")).toBeInTheDocument();
  expect(within(diff).getByText("+ fake second")).toBeInTheDocument();
});

const lookups = (names: string[]) => {
  push({
    kind: "assistantMessage",
    messageId: "m-fake-1",
    blocks: names.map((name, i) => ({
      type: "toolUse" as const,
      id: `t-fake-${i}`,
      name,
      input: { file_path: `/fake/work/fake-member-${i}.txt`, pattern: "fake-needle" },
    })),
  });
  names.forEach((_, i) => {
    push({ kind: "toolResult", toolUseId: `t-fake-${i}`, text: `FAKE-OUT-${i}`, isError: false });
  });
};

const nothingOfTheMembers = (count: number) => {
  for (let i = 0; i < count; i++) {
    expect(screen.queryByText(new RegExp(`FAKE-OUT-${i}`))).toBeNull();
  }
  expect(document.querySelector("pre")).toBeNull();
  expect(screen.queryByRole("figure", { name: "Diff" })).toBeNull();
};

test("groups_stay_folded", async () => {
  render(<ChatView sessionKey={sessionKey} title="Fake chat" cwd="/fake/work" />);
  lookups(["Read", "Grep", "Glob"]);
  await settle();
  const group = screen.getByRole("button", { name: "3 lookups" });
  expect(group).toHaveAttribute("aria-expanded", "false");
  for (let i = 0; i < 3; i++) expect(screen.queryByText(new RegExp(`fake-member-${i}`))).toBeNull();
  nothingOfTheMembers(3);

  fireEvent.click(group);
  await settle();
  expect(screen.getByRole("button", { name: "3 lookups" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  nothingOfTheMembers(3);
  cleanup();

  sessionKey = "k-fake-2";
  render(<ChatView sessionKey={sessionKey} title="Fake chat" cwd="/fake/work" />);
  lookups(["Read", "Read"]);
  await settle();
  expect(screen.getByRole("button", { name: "Read 2 files" })).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  for (let i = 0; i < 2; i++) expect(screen.queryByText(new RegExp(`fake-member-${i}`))).toBeNull();
  nothingOfTheMembers(2);
});
