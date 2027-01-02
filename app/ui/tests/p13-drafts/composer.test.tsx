import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mocks, resetApi } from "../workspace/helpers";
import {
  AGENT,
  ALPHA,
  agentKey,
  BETA,
  box,
  DRAFTS_KEY,
  type Loaded,
  listed,
  load,
  NOT_KEPT,
  NOW,
  ref,
  seed,
  sessionHolds,
  stored,
  type,
  wait,
} from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

let t: Loaded;

const ONE = ref("fake-agent-session-1");
const ONE_KEY = agentKey(ONE);

beforeEach(async () => {
  vi.resetModules();
  localStorage.clear();
  sessionStorage.clear();
  await import("../../src/api");
  resetApi();
  listed([ONE, ref("fake-resume-1"), ref("fake-listed-9", BETA, "fake-acp-agent")]);
  t = await load();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
  vi.setSystemTime(NOW);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  localStorage.clear();
  sessionStorage.clear();
});

test("a_draft_is_saved_after_typing_stops", () => {
  expect(t.drafts.draftKeyOf({ agent: AGENT, folder: ALPHA, id: ONE.id })).toBe(
    "a:claude-code|/work/alpha|fake-agent-session-1",
  );
  t.mount("s-fake-1", ONE_KEY);
  type("half a fake thought");
  wait(300);
  type("half a fake thought, more");
  wait(499);
  expect(stored()[ONE_KEY]).toBeUndefined();
  wait(1);
  const entry = stored()[ONE_KEY];
  expect(entry?.text).toBe("half a fake thought, more");
  expect(entry?.attachments).toBe(false);
  expect(entry?.at).toBeGreaterThanOrEqual(NOW.getTime());
  expect(entry?.at).toBeLessThanOrEqual(NOW.getTime() + 800);
  expect(sessionHolds("half a fake thought")).toBe(false);
});

test("a_new_session_draft_goes_to_session_storage", () => {
  const live = t.keyOf({ agent: AGENT, folder: ALPHA, id: null, liveKey: "s-fake-3" });
  expect(live).toBe("l:s-fake-3");
  expect(t.drafts.draftKeyOf({ agent: AGENT, folder: ALPHA, id: null })).toBeNull();
  expect(t.keyOf({ agent: AGENT, folder: ALPHA, id: ONE.id, liveKey: "s-fake-3" })).toBe(ONE_KEY);

  t.mount("s-fake-3", live);
  type("not yet named");
  wait(500);
  expect(sessionHolds("not yet named")).toBe(true);
  expect(localStorage.getItem("peroun.drafts") ?? "").not.toContain("not yet named");
});

test("the_draft_moves_when_the_agent_names_the_session", () => {
  const live = t.keyOf({ agent: AGENT, folder: ALPHA, id: null, liveKey: "s-fake-7" });
  const view = t.mount("s-fake-7", live);
  type("moving fake words");
  wait(500);
  expect(sessionHolds("moving fake words")).toBe(true);

  view.rekey(ONE_KEY);
  expect(box().value).toBe("moving fake words");
  wait(500);
  expect(stored()[ONE_KEY]?.text).toBe("moving fake words");
  expect(sessionHolds("moving fake words")).toBe(false);
});

test("an_existing_agent_draft_is_not_overwritten", () => {
  seed({ [ONE_KEY]: { text: "kept agent words" } });
  const live = t.keyOf({ agent: AGENT, folder: ALPHA, id: null, liveKey: "s-fake-8" });
  const view = t.mount("s-fake-8", live);
  type("live fake words");
  wait(500);

  view.rekey(ONE_KEY);
  expect(box().value).toBe("kept agent words");
  wait(500);
  expect(stored()[ONE_KEY]?.text).toBe("kept agent words");
});

test("a_resumed_session_loads_its_draft_before_the_agent_reports", () => {
  const resumed = ref("fake-resume-1");
  seed({ [agentKey(resumed)]: { text: "resumed fake words" } });
  const key = t.keyOf({ agent: AGENT, folder: ALPHA, id: resumed.id, liveKey: "s-fake-9" });
  expect(key).toBe(agentKey(resumed));
  t.mount("s-fake-9", key);
  expect(box().value).toBe("resumed fake words");
});

test("fill_unless_draft_keeps_a_draft", () => {
  const FILL = "Continue where you stopped.";
  seed({ [ONE_KEY]: { text: "my own fake words" } });
  t.mount("s-fake-1", ONE_KEY);
  expect(box().value).toBe("my own fake words");
  act(() => {
    t.drafts.fillUnlessDraft(ONE_KEY, FILL);
  });
  expect(box().value).toBe("my own fake words");
  cleanup();

  const empty = agentKey(ref("fake-resume-1"));
  t.mount("s-fake-2", empty);
  expect(box().value).toBe("");
  act(() => {
    t.drafts.fillUnlessDraft(empty, FILL);
  });
  expect(box().value).toBe(FILL);
});

test("send_clears_it", async () => {
  t.mount("s-fake-1", ONE_KEY);
  type("send these fake words");
  wait(500);
  expect(stored()[ONE_KEY]?.text).toBe("send these fake words");

  await act(async () => {
    fireEvent.keyDown(box(), { key: "Enter" });
  });
  expect(mocks.agentPrompt).toHaveBeenCalledWith(
    "s-fake-1",
    "send these fake words",
    expect.objectContaining({ attachments: [] }),
  );
  expect(stored()[ONE_KEY]).toBeUndefined();
  wait(1000);
  expect(stored()[ONE_KEY]).toBeUndefined();
  expect(t.drafts.hasDraft(ONE_KEY)).toBe(false);
});

test("a_listed_session_gets_its_draft", () => {
  const other = ref("fake-listed-9", BETA, "fake-acp-agent");
  seed({ [agentKey(other)]: { text: "listed fake words" } });
  const key = t.keyOf({ agent: other.agent, folder: BETA, id: other.id });
  expect(key).toBe("a:fake-acp-agent|/work/beta|fake-listed-9");
  expect(t.drafts.hasDraft(key)).toBe(true);
  t.mount("s-fake-4", key, BETA);
  expect(box().value).toBe("listed fake words");
});

test("another_folder_never_gets_it", () => {
  seed({ [ONE_KEY]: { text: "alpha only words" } });
  const elsewhere = t.keyOf({ agent: AGENT, folder: BETA, id: ONE.id });
  expect(elsewhere).not.toBe(ONE_KEY);
  expect(t.drafts.hasDraft(elsewhere)).toBe(false);
  t.mount("s-fake-5", elsewhere, BETA);
  expect(box().value).toBe("");
});

test("attachments_line_shows_once", () => {
  seed({ [ONE_KEY]: { text: "words with files", attachments: true } });
  t.mount("s-fake-1", ONE_KEY);
  expect(box().value).toBe("words with files");
  expect(screen.getByText(NOT_KEPT)).toBeInTheDocument();

  type("words with files, edited");
  expect(screen.queryByText(NOT_KEPT)).toBeNull();
  wait(500);
  expect(stored()[ONE_KEY]?.attachments).toBe(false);
  cleanup();

  t.mount("s-fake-1", ONE_KEY);
  expect(box().value).toBe("words with files, edited");
  expect(screen.queryByText(NOT_KEPT)).toBeNull();
});

test("a_text_over_64_kib_is_not_kept", () => {
  t.mount("s-fake-1", ONE_KEY);
  type("x".repeat(64 * 1024 + 1));
  wait(500);
  expect(stored()[ONE_KEY]).toBeUndefined();

  type("y".repeat(64 * 1024));
  wait(500);
  expect(stored()[ONE_KEY]?.text).toHaveLength(64 * 1024);
});

test("blocked_storage_is_quiet", () => {
  const alert = vi.spyOn(window, "alert").mockImplementation(() => {});
  t.mount("s-fake-1", ONE_KEY);
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("fake storage failure");
  });
  type("typed into a blocked store");
  expect(() => wait(600)).not.toThrow();
  expect(box().value).toBe("typed into a blocked store");
  type("typed into a blocked store, still");
  expect(() => wait(600)).not.toThrow();
  expect(box().value).toBe("typed into a blocked store, still");
  expect(screen.queryByRole("alert")).toBeNull();
  expect(alert).not.toHaveBeenCalled();
  cleanup();

  const read = Storage.prototype.getItem;
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(function (this: Storage, key: string) {
    if (this === sessionStorage || key === DRAFTS_KEY) throw new Error("fake storage failure");
    return read.call(this, key);
  });
  expect(() => t.mount("s-fake-6", agentKey(ref("fake-resume-1")))).not.toThrow();
  type("typed with no reads");
  expect(() => wait(600)).not.toThrow();
  expect(box().value).toBe("typed with no reads");
  expect(screen.queryByRole("alert")).toBeNull();
});
