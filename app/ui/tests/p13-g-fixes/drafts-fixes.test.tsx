import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  AGENT,
  ALPHA,
  agentKey,
  box,
  DRAFTS_KEY,
  type Loaded,
  listed,
  load,
  NOW,
  ref,
  seed,
  stored,
  type,
  wait,
} from "../p13-drafts/helpers";
import { resetApi } from "../workspace/helpers";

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
  listed([ONE]);
  t = await load();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
  vi.setSystemTime(NOW);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  localStorage.clear();
  sessionStorage.clear();
});

test("emptying_the_box_drops_the_draft", () => {
  t.mount("s-fake-1", ONE_KEY);
  type("a fake secret pasted by mistake");
  wait(500);
  expect(stored()[ONE_KEY]?.text).toBe("a fake secret pasted by mistake");
  type("");
  wait(500);
  expect(stored()[ONE_KEY]).toBeUndefined();
  expect(t.drafts.hasDraft(ONE_KEY)).toBe(false);
});

test("emptying_a_loaded_draft_drops_it", () => {
  seed({ [ONE_KEY]: { text: "fake words from before" } });
  t.mount("s-fake-2", ONE_KEY);
  expect(box().value).toBe("fake words from before");
  type("");
  wait(500);
  expect(stored()[ONE_KEY]).toBeUndefined();
});

test("a_moved_draft_keeps_its_attachments_flag", () => {
  const live = t.keyOf({ agent: AGENT, folder: ALPHA, id: null, liveKey: "s-fake-3" });
  sessionStorage.setItem(
    DRAFTS_KEY,
    JSON.stringify({
      [live]: { text: "fake words with files", at: NOW.getTime(), attachments: true },
    }),
  );
  const view = t.mount("s-fake-3", live);
  expect(box().value).toBe("fake words with files");
  view.rekey(ONE_KEY);
  expect(stored()[ONE_KEY]).toMatchObject({ text: "fake words with files", attachments: true });
});

test("the_size_limit_counts_bytes", () => {
  t.mount("s-fake-4", ONE_KEY);
  type("\u00e9".repeat(40 * 1024));
  wait(500);
  expect(stored()[ONE_KEY]).toBeUndefined();
});
