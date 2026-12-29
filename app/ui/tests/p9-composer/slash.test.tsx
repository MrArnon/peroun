// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { createChatStore } from "../../src/chat/sessionStore";
import { slashMatches } from "../../src/chat/slashMatch";
import { SLASH_ROWS_MAX } from "../../src/releaseLimits";
import { resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

type Command = { name: string; description: string; argumentHint: string };

const agentCommands: Command[] = JSON.parse(
  readFileSync(new URL("../../../../fixtures/release-1-0/commands.json", import.meta.url), "utf8"),
);
const names = (list: { name: string }[]) => list.map((c) => c.name);
const cmd = (name: string): Command => ({ name, description: "Fake.", argumentHint: "" });

let store: ReturnType<typeof createChatStore>;

const send = (event: Record<string, unknown>) =>
  act(() => {
    store.dispatch("k1", event as never);
  });

const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
const type = (value: string) => fireEvent.change(box(), { target: { value } });
const list = () => screen.getByRole("listbox", { name: "Slash commands" });

const mount = (commands: Command[]) => {
  render(<ChatView sessionKey="k1" title="My chat" cwd="/tmp/project" store={store} />);
  send({ kind: "commands", commands });
};

beforeEach(() => {
  resetApi();
  store = createChatStore();
});

afterEach(cleanup);

test("plugin_commands_match_by_their_own_name", () => {
  expect(names(slashMatches(agentCommands, "dra").shown)).toEqual(["demo-tools:draft-notes"]);
  expect(names(slashMatches(agentCommands, "draft").shown)).toEqual(["demo-tools:draft-notes"]);
  expect(names(slashMatches(agentCommands, "tid").shown)).toEqual(["demo-tools:tidy"]);
  expect(names(slashMatches(agentCommands, "demo").shown)).toEqual([
    "demo-tools:draft-notes",
    "demo-tools:tidy",
  ]);
  expect(slashMatches(agentCommands, "demo").more).toBe(0);
  expect(names(slashMatches(agentCommands, "reset").shown), "aliases are not matched").toEqual([]);
  expect(names(slashMatches(agentCommands, "cost").shown), "aliases are not matched").toEqual([]);
  expect(
    names(slashMatches(agentCommands, "sample").shown),
    "descriptions match after names",
  ).toEqual(names(agentCommands));

  mount(agentCommands);
  type("/dra");
  const options = within(list()).getAllByRole("option");
  expect(options).toHaveLength(1);
  expect(options[0]).toHaveAccessibleName(/demo-tools:draft-notes/);
  fireEvent.keyDown(box(), { key: "Enter" });
  expect(box().value).toBe("/demo-tools:draft-notes ");
  expect(screen.queryByRole("listbox")).not.toBeInTheDocument();

  type("/tid");
  expect(within(list()).getByRole("option", { name: /demo-tools:tidy/ })).toBeInTheDocument();
  fireEvent.keyDown(box(), { key: "Tab" });
  expect(box().value).toBe("/demo-tools:tidy ");
});

test("prefix_ranks_before_parts_before_contains", () => {
  const commands = [
    cmd("prefer"),
    cmd("compact"),
    cmd("demo-tools:read-me"),
    cmd("pkg/remove"),
    cmd("review"),
    cmd("tools_reindex"),
    cmd("/rebase"),
    cmd("score"),
  ];
  const { shown, more } = slashMatches(commands, "re");
  expect(names(shown)).toEqual([
    "review",
    "/rebase",
    "demo-tools:read-me",
    "pkg/remove",
    "tools_reindex",
    "prefer",
    "score",
  ]);
  expect(more).toBe(0);
  expect(names(shown)).not.toContain("compact");

  const parts = names(slashMatches(commands, "me").shown);
  expect(parts, "a part after a hyphen").toEqual(["demo-tools:read-me"]);
});

test("matching_ignores_case_and_keeps_the_agent_order", () => {
  expect(slashMatches(agentCommands, "DRA")).toEqual(slashMatches(agentCommands, "dra"));
  expect(slashMatches(agentCommands, "Demo-Tools:T")).toEqual(
    slashMatches(agentCommands, "demo-tools:t"),
  );

  const commands = [cmd("zeta-draft"), cmd("alpha-draft"), cmd("Draft-beta"), cmd("draft")];
  for (const query of ["dra", "DRA", "Dra"]) {
    const { shown } = slashMatches(commands, query);
    expect(names(shown), query).toEqual(["Draft-beta", "draft", "zeta-draft", "alpha-draft"]);
    expect(shown[0], "the same rows come back").toBe(commands[2]);
  }

  const all = slashMatches(agentCommands, "");
  expect(all.shown).toEqual(agentCommands);
  expect(all.more).toBe(0);
});

test("slash_rows_are_capped", () => {
  expect(SLASH_ROWS_MAX).toBe(50);
  const many = (n: number) =>
    Array.from({ length: n }, (_, i) => cmd(`fake-${String(i + 1).padStart(2, "0")}`));

  const fifty = slashMatches(many(50), "fake");
  expect(fifty.shown).toHaveLength(50);
  expect(fifty.more).toBe(0);

  const fiftyOne = many(51);
  const cut = slashMatches(fiftyOne, "fake");
  expect(cut.shown).toEqual(fiftyOne.slice(0, 50));
  expect(cut.more).toBe(1);
  expect(slashMatches(fiftyOne, "")).toEqual({ shown: fiftyOne.slice(0, 50), more: 1 });
  expect(slashMatches(many(52), "f").more).toBe(2);

  mount(fiftyOne);
  type("/");
  const rows = list();
  expect(within(rows).getAllByRole("option")).toHaveLength(50);
  const last = within(rows).getByText("and 1 more");
  expect(last.closest('[role="option"]')).toBeNull();
  expect(last.closest("[aria-selected]")).toBeNull();
  expect(within(rows).queryByRole("option", { name: /fake-51/ })).toBeNull();
  expect(within(rows).queryByRole("option", { name: /and 1 more/ })).toBeNull();

  fireEvent.mouseDown(last);
  fireEvent.click(last);
  expect(box().value, "the row accepts nothing").toBe("/");

  cleanup();
  store = createChatStore();
  mount(many(50));
  type("/");
  expect(within(list()).getAllByRole("option")).toHaveLength(50);
  expect(within(list()).queryByText(/and \d+ more/)).toBeNull();
});
