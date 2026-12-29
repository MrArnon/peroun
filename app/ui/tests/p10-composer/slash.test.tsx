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

const cmd = (name: string, description: string): Command => ({
  name,
  description,
  argumentHint: "",
});
const names = (list: { name: string }[]) => list.map((c) => c.name);

let store: ReturnType<typeof createChatStore>;

const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
const type = (value: string) => fireEvent.change(box(), { target: { value } });
const list = () => screen.getByRole("listbox", { name: "Slash commands" });

const mount = (commands: Command[]) => {
  render(<ChatView sessionKey="k1" title="Fake chat" cwd="/tmp/project" store={store} />);
  act(() => {
    store.dispatch("k1", { kind: "commands", commands } as never);
  });
};

beforeEach(() => {
  resetApi();
  store = createChatStore();
});

afterEach(cleanup);

const reviewing = [
  cmd("notes", "Draft review notes"),
  cmd("zeta", "REVIEW the plan"),
  cmd("preview", "Show a fake page"),
  cmd("alpha", "Nothing to see"),
  cmd("review", "Look over a fake change"),
  cmd("tools:review-all", "Fake batch"),
];

test("descriptions_match_after_names", () => {
  const { shown, more } = slashMatches(reviewing, "review");
  expect(names(shown)).toEqual(["review", "tools:review-all", "preview", "notes", "zeta"]);
  expect(more).toBe(0);
  expect(shown[3], "the same rows come back").toBe(reviewing[0]);
  expect(slashMatches(reviewing, "Review")).toEqual(slashMatches(reviewing, "review"));

  const named = slashMatches(reviewing, "fake");
  expect(names(named.shown), "descriptions keep the agent order").toEqual([
    "preview",
    "review",
    "tools:review-all",
  ]);

  const withoutText = [{ name: "bare" }, { name: "other", description: "A bare helper" }];
  expect(names(slashMatches(withoutText, "bare").shown)).toEqual(["bare", "other"]);
  expect(slashMatches(reviewing, "")).toEqual({ shown: reviewing, more: 0 });

  mount(reviewing);
  type("/review");
  const options = within(list()).getAllByRole("option");
  expect(options).toHaveLength(5);
  expect(options[0]).toHaveAccessibleName(/^\/?review\b/);
  expect(options[3]).toHaveAccessibleName(/notes/);
  expect(options[4]).toHaveAccessibleName(/zeta/);
  fireEvent.keyDown(box(), { key: "ArrowDown" });
  fireEvent.keyDown(box(), { key: "ArrowDown" });
  fireEvent.keyDown(box(), { key: "ArrowDown" });
  fireEvent.keyDown(box(), { key: "Enter" });
  expect(box().value).toBe("/notes ");
});

test("every_word_must_appear", () => {
  const commands = [
    cmd("one", "Draft sample notes"),
    cmd("two", "Sample list"),
    cmd("three", "notes only"),
    cmd("four", "  NOTES   about a SAMPLE  "),
    cmd("notes", "sample"),
  ];
  for (const query of ["sample notes", "notes sample", "  Sample\tNOTES  "]) {
    expect(names(slashMatches(commands, query).shown), JSON.stringify(query)).toEqual([
      "one",
      "four",
    ]);
  }
  expect(names(slashMatches(commands, "sample").shown)).toEqual(["one", "two", "four", "notes"]);
  expect(names(slashMatches(commands, "notes").shown)).toEqual(["notes", "one", "three", "four"]);
  expect(slashMatches(commands, "sample missing").shown).toEqual([]);
});

test("rows_stay_capped", () => {
  expect(SLASH_ROWS_MAX).toBe(50);
  const others = Array.from({ length: 20 }, (_, i) =>
    cmd(`other-${String(i + 1).padStart(2, "0")}`, "A fake helper"),
  );
  const fakes = Array.from({ length: 40 }, (_, i) =>
    cmd(`fake-${String(i + 1).padStart(2, "0")}`, "Plain"),
  );
  const commands = [...others, ...fakes];
  const { shown, more } = slashMatches(commands, "fake");
  expect(shown).toHaveLength(50);
  expect(shown).toEqual([...fakes, ...others.slice(0, 10)]);
  expect(more).toBe(10);
  expect(slashMatches(others, "helper")).toEqual({ shown: others, more: 0 });

  mount(commands);
  type("/fake");
  const rows = list();
  const options = within(rows).getAllByRole("option");
  expect(options).toHaveLength(50);
  expect(options[39]).toHaveAccessibleName(/fake-40/);
  expect(options[40]).toHaveAccessibleName(/other-01/);
  expect(within(rows).getByText("and 10 more")).toBeInTheDocument();
  expect(within(rows).queryByRole("option", { name: /other-11/ })).toBeNull();
});
