import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ACTIVITY_VIEWS_MAX } from "../../src/releaseLimits";
import {
  ACTIVITY_HIDDEN_KEY,
  setActivityHidden,
  useActivityHidden,
} from "../../src/workspace/activityPrefs";
import {
  button,
  drawn,
  flip,
  item,
  KEY,
  menuGone,
  nav,
  noButton,
  openOn,
  renderBar,
  seed,
  stored,
  VIEWS,
} from "./bar";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const ALL = VIEWS.map(([, name]) => name);
const FAILED = "Peroun could not save this choice.";

beforeEach(() => {
  localStorage.clear();
  seed(null);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  localStorage.clear();
  seed(null);
});

function Probe() {
  const hidden = useActivityHidden();
  return <output aria-label="Hidden views">{JSON.stringify(hidden)}</output>;
}

const probed = () =>
  JSON.parse(screen.getByRole("status", { name: "Hidden views" }).textContent ?? "null");

test("the_choice_is_stored", async () => {
  expect(ACTIVITY_HIDDEN_KEY).toBe(KEY);
  expect(KEY).toBe("peroun.activityHidden");
  await renderBar();
  expect(localStorage.getItem(KEY)).toBeNull();

  await flip("Files");
  expect(localStorage.getItem(KEY)).not.toBeNull();
  expect(stored()).toEqual(["files"]);

  await flip("Search");
  const two = stored() as string[];
  expect(Array.isArray(two)).toBe(true);
  expect([...two].sort()).toEqual(["files", "search"]);

  await flip("Files");
  expect(stored()).toEqual(["search"]);
  expect(drawn()).toEqual(ALL.filter((n) => n !== "Search"));

  // Its own writes, made outside the menu, reach the bar too.
  let answered = false;
  act(() => {
    answered = setActivityHidden(["config"]);
  });
  expect(answered).toBe(true);
  expect(stored()).toEqual(["config"]);
  await waitFor(() => noButton("Agent configuration"));
  expect(button("Search")).toBeInTheDocument();

  act(() => {
    setActivityHidden([]);
  });
  await waitFor(() => expect(drawn()).toEqual(ALL));
  expect(stored() ?? []).toEqual([]);
});

test("other_windows_follow", async () => {
  await renderBar();
  expect(drawn()).toEqual(ALL);

  act(() => seed(JSON.stringify(["search", "extensions"])));
  await waitFor(() =>
    expect(drawn()).toEqual(["Sessions", "Files", "Agent configuration", "Settings"]),
  );

  // Another key's event leaves the bar alone.
  act(() => {
    localStorage.setItem(KEY, JSON.stringify(["files"]));
    window.dispatchEvent(new StorageEvent("storage", { key: "peroun.somethingElse" }));
  });
  expect(drawn()).toEqual(["Sessions", "Files", "Agent configuration", "Settings"]);

  act(() => seed(JSON.stringify(["files"])));
  await waitFor(() => expect(drawn()).toEqual(ALL.filter((n) => n !== "Files")));

  act(() => seed(null));
  await waitFor(() => expect(drawn()).toEqual(ALL));

  // The checklist follows as well.
  act(() => seed(JSON.stringify(["sessions"])));
  await waitFor(() => noButton("Sessions"));
  const menu = await openOn(nav());
  expect(item(menu, "Sessions")).toHaveAttribute("aria-checked", "false");
  expect(item(menu, "Files")).toHaveAttribute("aria-checked", "true");
});

const NAME: Record<string, string> = Object.fromEntries(VIEWS);
const SIX = ["settings", "sessions", "files", "search", "extensions", "config"];
const SEVEN = ["settings", "sessions", "files", "search", "extensions", "unknown-view", "config"];

const CASES: [string, string | null, string[]][] = [
  ["absent", null, []],
  ["an unknown id", JSON.stringify(["files", "unknown-view"]), ["files"]],
  ["settings", JSON.stringify(["settings", "search"]), ["search"]],
  ["a repeat", JSON.stringify(["files", "search", "files"]), ["files", "search"]],
  ["entries that are not ids", JSON.stringify([3, "config", null, { id: "files" }]), ["config"]],
  ["an object", JSON.stringify({ files: true }), []],
  ["a string", JSON.stringify("files"), []],
  ["a number", "42", []],
  ["null", "null", []],
  ["invalid JSON", '["files"', []],
  ["six ids", JSON.stringify(SIX), ["sessions", "files", "search", "extensions", "config"]],
  // What comes after the sixth entry is not read.
  ["seven ids", JSON.stringify(SEVEN), ["sessions", "files", "search", "extensions"]],
];

test.each(CASES)("unknown_and_unreadable_storage_show_all: %s", async (_label, raw, hidden) => {
  expect(ACTIVITY_VIEWS_MAX).toBe(6);
  expect(SIX).toHaveLength(ACTIVITY_VIEWS_MAX);
  expect(SEVEN).toHaveLength(ACTIVITY_VIEWS_MAX + 1);
  seed(raw);
  render(<Probe />);
  expect(probed()).toEqual(hidden);
  await renderBar();
  expect(drawn()).toEqual(ALL.filter((n) => !hidden.map((id) => NAME[id]).includes(n)));
  expect(button("Settings")).toBeInTheDocument();
});

test("unknown_and_unreadable_storage_show_all: a read that throws", async () => {
  seed(JSON.stringify(["files"]));
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new Error("storage denied");
  });
  window.dispatchEvent(new StorageEvent("storage", { key: KEY }));
  render(<Probe />);
  expect(probed()).toEqual([]);
  await renderBar();
  expect(drawn()).toEqual(ALL);
});

test("a_refused_write_says_so", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  await renderBar();
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("storage full");
  });
  expect(setActivityHidden(["search"])).toBe(false);
  expect(drawn()).toEqual(ALL);

  await flip("Files");
  await menuGone();
  const note = await screen.findByText(FAILED);
  expect(note.closest('[role="status"], [aria-live="polite"], output')).not.toBeNull();
  expect(button("Files")).toBeInTheDocument();
  expect(drawn()).toEqual(ALL);
  expect(localStorage.getItem(KEY)).toBeNull();

  // A polite note for eight seconds.
  act(() => {
    vi.advanceTimersByTime(7_000);
  });
  expect(screen.getByText(FAILED)).toBeInTheDocument();
  act(() => {
    vi.advanceTimersByTime(1_500);
  });
  await waitFor(() => expect(screen.queryByText(FAILED)).not.toBeInTheDocument());
  expect(drawn()).toEqual(ALL);

  // The checklist still says what the bar shows.
  const menu = await openOn(nav());
  expect(item(menu, "Files")).toHaveAttribute("aria-checked", "true");
});
