import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import ChangesView from "../../src/changes/ChangesView";
import * as scm from "../../src/changes/scmApi";
import { createChatStore } from "../../src/chat/sessionStore";
import {
  branch,
  branchList,
  CWD,
  failed,
  mountReady,
  openBranchMenu,
  queryItem,
  queryItems,
  repoState,
  repoStateCalls,
  resetAll,
} from "./support";

vi.mock("../../src/api");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/changes/scmApi");
vi.mock("../../src/workspace/repoSignal", { spy: true });

beforeEach(() => {
  resetAll();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("hidden_characters_in_branch_names_show_as_marks", async () => {
  resetAll({
    branches: branchList([
      branch("main", { current: true }),
      branch("fake\u202ebeta"),
      branch("origin/fake\u200bremote", { remote: true }),
    ]),
  });
  await mountReady();
  await openBranchMenu("main");
  const shown = queryItems();
  expect(shown).toContain("fake<U+202E>beta");
  expect(shown).toContain("origin/fake<U+200B>remote");
  expect(shown.join("")).not.toMatch(/[\u202e\u200b]/);
});

test("a_format_character_is_refused_in_a_new_branch_name", async () => {
  await mountReady();
  await openBranchMenu("main");
  fireEvent.click(queryItem("Create branch…") as HTMLElement);
  const field = await screen.findByRole("textbox", { name: "New branch name" });
  fireEvent.change(field, { target: { value: "fake\u202ename" } });
  await waitFor(() => expect(field).toHaveAttribute("aria-invalid", "true"));
});

test("a_pointer_can_create_a_branch", async () => {
  await mountReady();
  await openBranchMenu("main");
  fireEvent.click(queryItem("Create branch…") as HTMLElement);
  const field = await screen.findByRole("textbox", { name: "New branch name" });
  const create = queryItem("Create") as HTMLElement;
  expect(create).toHaveAttribute("aria-disabled", "true");
  fireEvent.change(field, { target: { value: "fake-new" } });
  await waitFor(() => expect(create.getAttribute("aria-disabled")).not.toBe("true"));
  fireEvent.click(create);
  await waitFor(() =>
    expect(scm.gitCreateBranch).toHaveBeenCalledWith(CWD, "fake-new", expect.any(String)),
  );
});

test("menu_notes_are_reachable_in_menu_mode", async () => {
  resetAll({ branches: branchList([], true) });
  await mountReady();
  await openBranchMenu("main");
  expect(queryItem("No branches yet")).toHaveAttribute("aria-disabled", "true");
  expect(queryItem("More branches than are listed")).toHaveAttribute("aria-disabled", "true");
});

test("a_settled_turn_reads_the_repository_again", async () => {
  vi.mocked(scm.gitRepoState).mockResolvedValue(repoState());
  const store = createChatStore();
  const say = (id: string, seq: number) =>
    store.dispatch("k-turn", { kind: "assistantMessage", messageId: id, blocks: [] }, seq);
  say("m1", 1);
  render(
    <ChangesView sessionKey="k-turn" cwd={CWD} store={store} visible onOpenTerminal={vi.fn()} />,
  );
  await screen.findByRole("textbox", { name: "Commit message" });
  await act(async () => {});
  const before = repoStateCalls();
  act(() => say("m2", 2));
  await waitFor(() => expect(repoStateCalls()).toBeGreaterThan(before));
});

test("a_refused_control_shows_its_reason_to_a_pointer", async () => {
  resetAll({ state: repoState({ upstream: null }) });
  await mountReady();
  expect(screen.getByRole("button", { name: "Pull" })).toHaveAttribute(
    "title",
    "This branch has no upstream",
  );
});

test("a_failed_read_after_a_step_keeps_its_alert", async () => {
  await mountReady();
  vi.mocked(scm.gitPull).mockResolvedValue(failed("other", "Fake pull reason", "fake output"));
  vi.mocked(scm.gitRepoState).mockRejectedValue(new Error("fake read error"));
  fireEvent.click(screen.getByRole("button", { name: "Pull" }));
  expect(await screen.findByText("Could not read this repository")).toBeInTheDocument();
  expect(screen.getByRole("alert")).toHaveTextContent("Fake pull reason");
});
