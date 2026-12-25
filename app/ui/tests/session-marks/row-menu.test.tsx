import "@testing-library/jest-dom/vitest";
// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { LiveSession } from "../../src/api";
import { SessionSidebar } from "../../src/SessionSidebar";
import { LiveSessions } from "../../src/workspace/LiveSessions";
import { sessionMarks, setSessionMarks } from "../../src/workspace/sessionMeta";
import { mocks } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const row = (id: string, title: string, cwd: string, updatedMs: number) => ({
  id,
  parentId: null,
  title,
  cwd,
  gitBranch: null,
  updatedMs,
  userMessages: 1,
  childCount: 0,
});

const ROWS = [
  row("id-1", "Fix the parser", "/work/alpha", 900),
  row("id-2", "Tidy the docs", "/work/alpha", 500),
  row("id-3", "Beta chores", "/work/beta", 300),
];
const IDS = ["id-1", "id-2", "id-3", "id-live"];

const live = (key: string, cwd: string, agentSessionId: string | null): LiveSession => ({
  key,
  cwd,
  resumeId: null,
  agentSessionId,
  profileId: null,
  state: "ready",
});

const noop = () => {};

const renderBoth = async (
  sessions: LiveSession[] = [live("k1", "/work/alpha", "id-1")],
  onSelect: (id: string) => void = noop,
  shown = "Fix the parser",
) => {
  const history = render(<SessionSidebar onSelect={onSelect} />);
  const liveView = render(
    <LiveSessions
      sessions={sessions}
      attention={{}}
      onOpen={noop}
      onDismiss={noop}
      onClearClosed={noop}
    />,
  );
  await screen.findByRole("option", { name: shown });
  return { history: within(history.container), live: within(liveView.container) };
};

const option = (name: string) => screen.getByRole("option", { name });

const openMenuOn = async (target: HTMLElement) => {
  fireEvent.contextMenu(target, { clientX: 40, clientY: 60 });
  return screen.findByRole("menu");
};

const menuKey = (menu: HTMLElement, key: string) => {
  const active = document.activeElement;
  const target = active instanceof HTMLElement && menu.contains(active) ? active : menu;
  fireEvent.keyDown(target, { key });
};

const choose = async (target: HTMLElement, item: string) => {
  const menu = await openMenuOn(target);
  fireEvent.click(within(menu).getByRole("menuitem", { name: item }));
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
};

// Browsers submit a form when Enter is pressed in its text field unless a handler prevents it.
const pressEnter = (field: HTMLInputElement) => {
  const notPrevented = fireEvent.keyDown(field, { key: "Enter" });
  if (notPrevented && field.form) fireEvent.submit(field.form);
};

const group = (name: string) => screen.getByRole("group", { name });

const precedes = (a: HTMLElement, b: HTMLElement) =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

const decorations = (el: HTMLElement) =>
  new Set(el.querySelectorAll('svg, [aria-hidden="true"]')).size;

// Vitest turns imported CSS into an empty module, so the UI's stylesheets are read as text.
const srcDir = fileURLToPath(import.meta.url.replace(/tests\/session-marks\/[^/]+$/, "src/"));
const boldSelectors: string[] = (readdirSync(srcDir, { recursive: true }) as string[])
  .filter((f: string) => f.endsWith(".css"))
  .flatMap((f: string) => {
    const css = (readFileSync(`${srcDir}${f}`, "utf8") as string).replace(/\/\*[\s\S]*?\*\//g, "");
    return [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
      .filter((m) => /font-weight\s*:\s*(bold|bolder|[6-9]00)\b/.test(m[2]))
      .flatMap((m) => m[1].split(","))
      .map((s) => s.trim());
  });

const matchesAny = (el: Element) =>
  boldSelectors.some((s) => {
    try {
      return el.matches(s);
    } catch {
      return false;
    }
  });

const isBold = (text: HTMLElement, rowEl: HTMLElement) => {
  for (let el: HTMLElement | null = text; el; el = el.parentElement) {
    if (el.tagName === "STRONG" || el.tagName === "B") return true;
    if (/^(bold|bolder|[6-9]00)$/.test(getComputedStyle(el).fontWeight)) return true;
    if (matchesAny(el)) return true;
    if (el === rowEl) break;
  }
  return false;
};

beforeEach(() => {
  localStorage.clear();
  mocks.listSessions.mockResolvedValue(ROWS);
  mocks.searchSessions.mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
  for (const id of IDS) {
    setSessionMarks(id, { name: "", pinned: false, archived: false, unread: false });
  }
  localStorage.clear();
});

test("context_menu_opens_on_a_row", async () => {
  await renderBoth();
  const target = option("Fix the parser");

  const menu = await openMenuOn(target);
  for (const name of ["Rename…", "Pin", "Mark as unread", "Archive"]) {
    expect(within(menu).getByRole("menuitem", { name })).toBeInTheDocument();
  }
  expect(within(menu).queryByRole("menuitem", { name: "Unpin" })).not.toBeInTheDocument();
  menuKey(menu, "Escape");
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
  expect(option("Fix the parser")).toHaveFocus();

  act(() => option("Tidy the docs").focus());
  fireEvent.keyDown(option("Tidy the docs"), { key: "F10", shiftKey: true });
  const byShift = await screen.findByRole("menu");
  expect(within(byShift).getByRole("menuitem", { name: "Pin" })).toBeInTheDocument();
  menuKey(byShift, "Escape");
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
  expect(option("Tidy the docs")).toHaveFocus();

  act(() => option("Beta chores").focus());
  fireEvent.keyDown(option("Beta chores"), { key: "ContextMenu" });
  const byKey = await screen.findByRole("menu");
  expect(within(byKey).getByRole("menuitem", { name: "Archive" })).toBeInTheDocument();
  menuKey(byKey, "Escape");
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
  expect(option("Beta chores")).toHaveFocus();
});

test("pin_moves_the_row_to_pinned", async () => {
  await renderBoth();
  expect(within(group("alpha")).getByRole("option", { name: "Fix the parser" })).toBeVisible();
  expect(screen.queryByRole("group", { name: "Pinned" })).not.toBeInTheDocument();

  await choose(option("Fix the parser"), "Pin");

  const pinned = await screen.findByRole("group", { name: "Pinned" });
  expect(precedes(pinned, group("alpha"))).toBe(true);
  expect(precedes(pinned, group("beta"))).toBe(true);
  expect(screen.getAllByRole("heading", { level: 2 })[0]).toHaveTextContent("Pinned");
  expect(within(pinned).getByRole("option", { name: "Fix the parser" })).toBeVisible();
  expect(screen.getAllByRole("option", { name: "Fix the parser" })).toHaveLength(1);
  const alpha = within(group("alpha"));
  expect(alpha.queryByRole("option", { name: "Fix the parser" })).not.toBeInTheDocument();
  expect(alpha.getByRole("option", { name: "Tidy the docs" })).toBeInTheDocument();
  expect(sessionMarks("id-1")).toMatchObject({ pinned: true });
  await waitFor(() => expect(option("Fix the parser")).toHaveFocus());

  const menu = await openMenuOn(option("Fix the parser"));
  expect(within(menu).getByRole("menuitem", { name: "Unpin" })).toBeInTheDocument();
  expect(within(menu).queryByRole("menuitem", { name: "Pin" })).not.toBeInTheDocument();
});

test("rename_shows_everywhere", async () => {
  const view = await renderBoth();
  expect(view.live.getByRole("button", { name: /^alpha — / })).toBeInTheDocument();

  await choose(option("Fix the parser"), "Rename…");
  const dialog = await screen.findByRole("dialog", { name: "Rename session" });
  expect(within(dialog).getByText("Leave empty to use the agent's title.")).toBeInTheDocument();
  expect(within(dialog).getByRole("button", { name: "Save" })).toBeInTheDocument();
  expect(within(dialog).getByRole("button", { name: "Cancel" })).toBeInTheDocument();
  const field = within(dialog).getByRole("textbox", { name: "Session name" }) as HTMLInputElement;
  fireEvent.change(field, { target: { value: "Alpha work" } });
  pressEnter(field);

  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Rename session" })).not.toBeInTheDocument(),
  );
  expect(view.history.getByRole("option", { name: "Alpha work" })).toBeInTheDocument();
  expect(view.history.queryByRole("option", { name: "Fix the parser" })).not.toBeInTheDocument();
  expect(view.live.getByRole("button", { name: /^Alpha work — / })).toBeInTheDocument();
  expect(view.live.queryByRole("button", { name: /^alpha — / })).not.toBeInTheDocument();
  await waitFor(() => expect(option("Alpha work")).toHaveFocus());

  await choose(option("Alpha work"), "Rename…");
  const cancelled = await screen.findByRole("dialog", { name: "Rename session" });
  const kept = within(cancelled).getByRole("textbox", { name: "Session name" }) as HTMLInputElement;
  expect(kept).toHaveValue("Alpha work");
  fireEvent.change(kept, { target: { value: "Not saved" } });
  fireEvent.keyDown(kept, { key: "Escape" });
  await waitFor(() =>
    expect(screen.queryByRole("dialog", { name: "Rename session" })).not.toBeInTheDocument(),
  );
  expect(option("Alpha work")).toBeInTheDocument();
  await waitFor(() => expect(option("Alpha work")).toHaveFocus());

  await choose(option("Alpha work"), "Rename…");
  const again = await screen.findByRole("dialog", { name: "Rename session" });
  const cleared = within(again).getByRole("textbox", { name: "Session name" }) as HTMLInputElement;
  fireEvent.change(cleared, { target: { value: "" } });
  pressEnter(cleared);

  await waitFor(() => expect(option("Fix the parser")).toBeInTheDocument());
  expect(screen.queryByRole("option", { name: "Alpha work" })).not.toBeInTheDocument();
  expect(view.live.getByRole("button", { name: /^alpha — / })).toBeInTheDocument();
  expect(sessionMarks("id-1")?.name).toBeUndefined();
});

test("unread_is_shown_and_cleared", async () => {
  const onSelect = vi.fn();
  await renderBoth(undefined, onSelect);
  const plain = option("Fix the parser");
  expect(plain).not.toHaveAccessibleDescription(/Unread/);
  expect(isBold(within(plain).getByText("Fix the parser"), plain)).toBe(false);
  const plainDecorations = decorations(plain);

  await choose(plain, "Mark as unread");

  await waitFor(() => expect(option("Fix the parser")).toHaveAccessibleDescription(/Unread/));
  const unread = option("Fix the parser");
  expect(decorations(unread)).toBeGreaterThan(plainDecorations);
  expect(isBold(within(unread).getByText("Fix the parser"), unread)).toBe(true);
  const unreadDecorations = decorations(unread);
  expect(option("Tidy the docs")).not.toHaveAccessibleDescription(/Unread/);
  const menu = await openMenuOn(unread);
  expect(within(menu).getByRole("menuitem", { name: "Mark as read" })).toBeInTheDocument();
  menuKey(menu, "Escape");
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());

  fireEvent.click(option("Fix the parser"));

  expect(onSelect).toHaveBeenCalledWith("id-1");
  await waitFor(() => expect(option("Fix the parser")).not.toHaveAccessibleDescription(/Unread/));
  expect(decorations(option("Fix the parser"))).toBeLessThan(unreadDecorations);
  expect(sessionMarks("id-1")?.unread).toBeFalsy();
});

test("archive_hides_the_row", async () => {
  await renderBoth();
  await choose(option("Fix the parser"), "Archive");

  await waitFor(() =>
    expect(screen.queryByRole("option", { name: "Fix the parser" })).not.toBeInTheDocument(),
  );
  expect(option("Tidy the docs")).toBeInTheDocument();
  expect(option("Beta chores")).toBeInTheDocument();
  expect(sessionMarks("id-1")).toMatchObject({ archived: true });
});

test("live_rows_without_an_id_have_no_menu", async () => {
  const view = await renderBoth([
    live("k1", "/work/gamma", null),
    live("k2", "/work/delta", "id-live"),
  ]);
  const noId = view.live.getByRole("button", { name: /^gamma — / });

  fireEvent.contextMenu(noId, { clientX: 10, clientY: 10 });
  act(() => noId.focus());
  fireEvent.keyDown(noId, { key: "F10", shiftKey: true });
  fireEvent.keyDown(noId, { key: "ContextMenu" });
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 100));
  });
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();

  const withId = view.live.getByRole("button", { name: /^delta — / });
  const menu = await openMenuOn(withId);
  expect(within(menu).getByRole("menuitem", { name: "Pin" })).toBeInTheDocument();
  menuKey(menu, "Escape");
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
  expect(view.live.getByRole("button", { name: /^delta — / })).toHaveFocus();
});

test("names_are_inert", async () => {
  setSessionMarks("id-1", { name: "<b>x</b>" });
  const view = await renderBoth(undefined, noop, "<b>x</b>");

  const named = view.history.getByRole("option", { name: "<b>x</b>" });
  expect(within(named).getByText("<b>x</b>")).toBeInTheDocument();
  expect(view.live.getByRole("button", { name: /^<b>x<\/b> — / })).toBeInTheDocument();
  expect(document.body.querySelector("b")).toBeNull();
});
