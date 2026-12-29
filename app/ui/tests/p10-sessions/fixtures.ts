import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect } from "vitest";
import type { SessionRow } from "../../src/api";
import { setSessionMarks } from "../../src/workspace/sessionMeta";

export const HIDDEN_SESSIONS_KEY = "peroun.hiddenSessions";
export const EXPANDED_KEY = "peroun.expandedGroups";
export const COLLAPSED_KEY = "peroun.collapsedGroups";
export const NO_FOLDER_KEY = "(no folder)";
export const OTHER_FOLDERS = "Other folders";
export const HIDDEN_MAX = 5_000;

type State = "known" | "temporary" | "gone" | "elsewhere";

export const row = (
  id: string,
  title: string,
  cwd: string | null,
  projectCwd: string | null | undefined,
  updatedMs: number,
): SessionRow =>
  ({
    id,
    parentId: null,
    title,
    cwd,
    ...(projectCwd === undefined ? {} : { projectCwd }),
    gitBranch: null,
    updatedMs,
    userMessages: 1,
    childCount: 0,
  }) as SessionRow;

// One known project whose session moved into a subfolder, one known project without
// `projectCwd`, and one session for each other kind of folder.
export const ROWS: SessionRow[] = [
  row("a1", "Alpha work", "/work/alpha/web", "/work/alpha", 900),
  row("t1", "Scratch run", "/tmp/fake-scratch", "/tmp/fake-scratch", 800),
  row("g1", "Old gone run", "/fake-gone/old-web", "/fake-gone/old-web", 700),
  row("n1", "Loose chat", null, null, 600),
  row("e1", "Elsewhere run", "/fake-elsewhere/web/deeper", "/fake-elsewhere/web", 500),
  row("b1", "Beta work", "/work/beta", undefined, 300),
  row("a2", "Alpha older", "/work/alpha", "/work/alpha", 100),
];

export const STATES: Record<string, State> = {
  "/work/alpha": "known",
  "/work/beta": "known",
  "/tmp/fake-scratch": "temporary",
  "/fake-gone/old-web": "gone",
  "/fake-elsewhere/web": "elsewhere",
};

export const OTHER_TITLES = ["Scratch run", "Old gone run", "Loose chat", "Elsewhere run"];
export const IDS = ROWS.map((r) => r.id);

export const clearMarks = () => {
  for (const id of IDS) {
    setSessionMarks(id, { name: "", pinned: false, archived: false, unread: false });
  }
};

const KNOWN_HEADINGS = new Set([
  "alpha",
  "beta",
  "web",
  "fake-scratch",
  "old-web",
  "Pinned",
  OTHER_FOLDERS,
  "Other sessions",
  NO_FOLDER_KEY,
]);

export const groupHeadings = () =>
  screen
    .getAllByRole("heading", { level: 2 })
    .map((h) => h.textContent?.trim() ?? "")
    .filter((text) => KNOWN_HEADINGS.has(text));

export const titled = (title: string) => new RegExp(title.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));

export const option = (title: string) => screen.getByRole("option", { name: titled(title) });
export const queryOption = (title: string) => screen.queryByRole("option", { name: titled(title) });

export const group = (name: string) => screen.getByRole("group", { name });

export const precedes = (a: Element, b: Element) =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

export const storedIds = (): string[] => {
  const raw = localStorage.getItem(HIDDEN_SESSIONS_KEY);
  const parsed: unknown = raw ? JSON.parse(raw) : [];
  return Array.isArray(parsed)
    ? parsed.map((e) => (typeof e === "string" ? e : String((e as { id?: unknown }).id)))
    : [];
};

export const expandOtherFolders = async () => {
  const toggle = await screen.findByRole("button", { name: OTHER_FOLDERS });
  if (toggle.getAttribute("aria-expanded") !== "true") fireEvent.click(toggle);
  await waitFor(() =>
    expect(screen.getByRole("button", { name: OTHER_FOLDERS })).toHaveAttribute(
      "aria-expanded",
      "true",
    ),
  );
};

export const chooseFromMenu = async (target: HTMLElement, item: string) => {
  fireEvent.contextMenu(target, { clientX: 40, clientY: 60 });
  const menu = await screen.findByRole("menu");
  fireEvent.click(await within(menu).findByRole("menuitem", { name: item }));
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
};

export const hideRow = (title: string) => chooseFromMenu(option(title), "Hide from the list");

// The header's "Hide all" is either its own button or an item in the header's menu.
export const hideAll = async () => {
  const target = await waitFor(() => {
    const el =
      screen.queryByRole("button", { name: "Hide all" }) ??
      screen.queryByRole("button", { name: `Options for ${OTHER_FOLDERS}` });
    if (!el) throw new Error("the Other folders header offers no Hide all");
    return el;
  });
  fireEvent.click(target);
  if (
    target.getAttribute("aria-label") !== "Hide all" &&
    target.textContent?.trim() !== "Hide all"
  ) {
    fireEvent.click(await screen.findByRole("menuitem", { name: "Hide all" }));
  }
};

export const showHiddenButton = () =>
  screen.queryByRole("button", { name: /^Show hidden sessions/ });

// "Show in the list" beside one shown hidden session: a button, else an item in its menu.
export const showInList = async (title: string) => {
  const buttons = await waitFor(() => {
    const found = screen
      .queryAllByRole("button", { name: /in the list/ })
      .filter((b) => !/Hide/.test(b.textContent ?? ""));
    const text = screen.queryAllByText(titled(title));
    if (found.length === 0 && text.length === 0) throw new Error(`${title} is not shown`);
    return found;
  });
  if (buttons.length === 1) {
    fireEvent.click(buttons[0]);
    return;
  }
  const named = buttons.find((b) => titled(title).test(b.getAttribute("aria-label") ?? ""));
  if (named) {
    fireEvent.click(named);
    return;
  }
  const holder = screen.getAllByText(titled(title)).at(-1) as HTMLElement;
  const scoped = holder.closest("li, [role='listitem'], [role='option'], [role='row']");
  const inside = scoped
    ? within(scoped as HTMLElement).queryByRole("button", { name: /in the list/ })
    : null;
  if (inside) {
    fireEvent.click(inside);
    return;
  }
  await chooseFromMenu(holder, "Show in the list");
};
