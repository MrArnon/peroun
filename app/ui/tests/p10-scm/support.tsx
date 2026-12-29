// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, type Mock, vi } from "vitest";
import type {
  BranchList,
  ChangedFile,
  ChangeList,
  FileDiff,
  GitStep,
  RepoState,
  StatusEntry,
  StatusList,
} from "../../src/api";
import * as api from "../../src/api";
import ChangesView from "../../src/changes/ChangesView";
import * as scm from "../../src/changes/scmApi";
import { createChatStore } from "../../src/chat/sessionStore";
import * as editorApi from "../../src/editor/editorApi";

export const CWD = "/repo";

type Failures = {
  cases: Record<string, { lines: string[]; hook?: string }>;
  checkRefFormatBranch: Record<string, { exit: number; out: string }>;
};
export const FAILURES: Failures = JSON.parse(
  readFileSync(
    new URL("../../../../fixtures/release-1-1/git-failures.json", import.meta.url),
    "utf8",
  ) as string,
);
export const linesOf = (name: string): string[] => FAILURES.cases[name].lines;

export const repoState = (over: Partial<RepoState> = {}): RepoState => ({
  repo: true,
  branch: "main",
  head: "0000001",
  unborn: false,
  upstream: "origin/main",
  ahead: 0,
  behind: 0,
  remotes: ["origin"],
  operation: null,
  lastMessage: "Fake last subject\n\nFake last body",
  mergeMessage: null,
  ...over,
});

type Branch = BranchList["branches"][number];
export const branch = (name: string, over: Partial<Branch> = {}): Branch => ({
  name,
  current: false,
  upstream: null,
  remote: false,
  ...over,
});
export const branchList = (branches: Branch[], truncated = false): BranchList => ({
  branches,
  truncated,
});
export const BRANCHES = branchList([
  branch("main", { current: true, upstream: "origin/main" }),
  branch("fake-beta"),
  branch("fake-gamma"),
  branch("origin/fake-remote-only", { remote: true }),
]);

export const done = (summary: string | null = null, output = ""): GitStep => ({
  kind: "done",
  summary,
  output,
});
type Code = Extract<GitStep, { kind: "failed" }>["code"];
export const failed = (code: Code, reason: string, output = "", hook: string | null = null) =>
  ({ kind: "failed", code, reason, hook, output }) as GitStep;
export const CANCELLED: GitStep = { kind: "cancelled" };

export function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  let reject: (reason: unknown) => void = () => {};
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

export const entry = (path: string, over: Partial<StatusEntry> = {}): StatusEntry => ({
  path,
  oldPath: null,
  staged: null,
  unstaged: null,
  untracked: false,
  ignored: false,
  conflicted: false,
  ...over,
});
export const STAGED: StatusEntry[] = [entry("src/fake-staged.ts", { staged: "modified" })];
export const UNSTAGED: StatusEntry[] = [
  entry("src/fake-a.ts", { unstaged: "modified" }),
  entry("fake-new.txt", { untracked: true }),
];
const PATHS = ["src/fake-staged.ts", "src/fake-a.ts", "fake-new.txt"];

const changed = (path: string): ChangedFile => ({
  path,
  oldPath: null,
  status: "modified",
  additions: 1,
  deletions: 1,
  binary: false,
});
const changeList = (paths: string[]): ChangeList => ({
  repo: true,
  files: paths.map(changed),
  ignored: [],
  truncated: false,
});
const statusList = (entries: StatusEntry[]): StatusList => ({
  repo: true,
  branch: "main",
  entries,
  truncated: false,
});
const fileDiff = (path: string): FileDiff => ({
  path,
  status: "modified",
  binary: false,
  tooLarge: false,
  hunks: [],
});

type AnyMock = Mock<(...args: unknown[]) => unknown>;
function answerIfThere(mod: object, name: string, impl: (...args: never[]) => unknown) {
  const f = (mod as Record<string, unknown>)[name];
  if (typeof f === "function" && "mockReset" in f) {
    (f as AnyMock).mockReset().mockImplementation(impl as (...args: unknown[]) => unknown);
  }
}

export const onOpenTerminal = vi.fn();

export type Setup = {
  state?: RepoState;
  entries?: StatusEntry[];
  branches?: BranchList;
};

export function resetAll(setup: Setup = {}) {
  const entries = setup.entries ?? STAGED;
  const paths = entries.map((e) => e.path);
  answerIfThere(api, "gitChanges", () => Promise.resolve(changeList(paths)));
  answerIfThere(api, "gitFileDiff", (_cwd: string, path: string) =>
    Promise.resolve(fileDiff(path)),
  );
  answerIfThere(api, "resolvePath", (cwd: string, path: string) =>
    Promise.resolve(`${cwd}/${path}`),
  );
  answerIfThere(api, "openPath", () => Promise.resolve());
  answerIfThere(api, "editorDirty", () => Promise.resolve());
  answerIfThere(api, "editorExit", () => Promise.resolve());
  answerIfThere(editorApi, "gitStatus", () => Promise.resolve(statusList(entries)));
  answerIfThere(editorApi, "gitFileDiffSide", (_cwd: string, path: string) =>
    Promise.resolve(fileDiff(path)),
  );

  vi.mocked(scm.gitRepoState)
    .mockReset()
    .mockResolvedValue(setup.state ?? repoState());
  vi.mocked(scm.gitBranches)
    .mockReset()
    .mockResolvedValue(setup.branches ?? BRANCHES);
  for (const name of [
    "gitCommit",
    "gitSwitch",
    "gitCreateBranch",
    "gitPush",
    "gitPull",
    "gitFetch",
    "gitStage",
    "gitUnstage",
    "gitDiscard",
    "gitStageHunk",
    "gitUnstageHunk",
    "gitDiscardHunk",
  ]) {
    answerIfThere(scm, name, () => Promise.resolve(done()));
  }
  vi.mocked(scm.gitStepCancel).mockReset().mockResolvedValue(undefined);
  onOpenTerminal.mockReset();
  if (!Element.prototype.scrollIntoView) Element.prototype.scrollIntoView = () => {};
}

function sessionStore(key: string) {
  const store = createChatStore();
  store.dispatch(
    key,
    {
      kind: "assistantMessage",
      messageId: "m1",
      blocks: PATHS.map((p, i) => ({
        type: "toolUse" as const,
        id: `t${i}`,
        name: "Edit",
        input: { file_path: `${CWD}/${p}`, old_string: "x", new_string: "y" },
      })),
    },
    1,
  );
  return store;
}

export function mount(key = "k-scm") {
  const store = sessionStore(key);
  const view = (visible: boolean) => (
    <ChangesView
      sessionKey={key}
      cwd={CWD}
      store={store}
      visible={visible}
      onOpenTerminal={onOpenTerminal}
    />
  );
  const utils = render(view(true));
  return { ...utils, view };
}

export async function mountReady(key?: string) {
  const utils = mount(key);
  await screen.findByRole("textbox", { name: "Commit message" });
  await waitFor(() => expect(scm.gitRepoState).toHaveBeenCalledWith(CWD));
  await act(async () => {});
  return utils;
}

export const messageBox = () =>
  screen.getByRole("textbox", { name: "Commit message" }) as HTMLTextAreaElement;
export const commitButton = () => screen.getByRole("button", { name: "Commit" });
export const amendBox = () =>
  screen.getByRole("checkbox", { name: "Amend the last commit" }) as HTMLInputElement;
export const typeMessage = (text: string) =>
  fireEvent.change(messageBox(), { target: { value: text } });
export const modEnter = (mac = false) =>
  fireEvent.keyDown(messageBox(), {
    key: "Enter",
    code: "Enter",
    ctrlKey: !mac,
    metaKey: mac,
  });

export function setPlatform(mac: boolean) {
  vi.spyOn(navigator, "platform", "get").mockReturnValue(mac ? "MacIntel" : "Win32");
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(
    mac
      ? "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7; Fake)"
      : "Mozilla/5.0 (Windows NT 10.0; Win64; x64; Fake)",
  );
}

export function refused(el: HTMLElement, reason?: string | RegExp) {
  expect(el).toHaveAttribute("aria-disabled", "true");
  expect(el).not.toHaveAttribute("disabled");
  if (reason !== undefined) expect(el).toHaveAccessibleDescription(reason);
}
export function allowed(el: HTMLElement) {
  expect(el.getAttribute("aria-disabled")).not.toBe("true");
  expect(el).not.toHaveAttribute("disabled");
}

export const pushButton = () => screen.getByRole("button", { name: /^Push(, \d+ to push)?$/ });
export const queryPushButton = () =>
  screen.queryByRole("button", { name: /^Push(, \d+ to push)?$/ });
export const pullButton = () => screen.getByRole("button", { name: /^Pull(, \d+ to pull)?$/ });
export const publishButton = () => screen.getByRole("button", { name: "Publish branch" });
export const pushOrPublish = () =>
  queryPushButton() ?? screen.getByRole("button", { name: "Publish branch" });

const ITEM_ROLES = ["menuitem", "menuitemradio", "menuitemcheckbox"] as const;
export function queryItem(name: string | RegExp, root: HTMLElement = document.body) {
  for (const role of ITEM_ROLES) {
    const found = within(root).queryAllByRole(role, { name });
    if (found.length > 0) return found[0];
  }
  return null;
}
export const queryItems = () =>
  ITEM_ROLES.flatMap((role) => screen.queryAllByRole(role)).map((el) =>
    (el.textContent ?? "").trim(),
  );

async function appears(name: string | RegExp): Promise<HTMLElement | null> {
  try {
    await waitFor(() => expect(queryItem(name)).not.toBeNull(), { timeout: 500 });
    return queryItem(name);
  } catch {
    return null;
  }
}

const menuTriggers = () =>
  screen
    .getAllByRole("button")
    .filter((b) => /^(menu|true)$/.test(b.getAttribute("aria-haspopup") ?? ""));

// Which button holds which menu is the implementer's choice; any trigger that shows the item counts.
export async function openMenuHaving(
  name: string | RegExp,
  contextOn?: () => HTMLElement,
): Promise<HTMLElement> {
  const already = queryItem(name);
  if (already) return already;
  for (const trigger of menuTriggers()) {
    fireEvent.click(trigger);
    const found = await appears(name);
    if (found) return found;
    fireEvent.keyDown(document.activeElement ?? trigger, { key: "Escape" });
    if (trigger.getAttribute("aria-expanded") === "true") fireEvent.click(trigger);
  }
  if (contextOn) {
    fireEvent.contextMenu(contextOn());
    const found = await appears(name);
    if (found) return found;
  }
  throw new Error(`no menu offers ${String(name)}`);
}

export const branchButton = (label: string) => {
  const found = menuTriggers().find((b) => (b.textContent ?? "").includes(label));
  if (!found) throw new Error(`no branch menu button showing ${label}`);
  return found;
};
export async function openBranchMenu(label = "main") {
  fireEvent.click(branchButton(label));
  await screen.findByRole("menu");
  await waitFor(() => expect(scm.gitBranches).toHaveBeenCalledWith(CWD));
  await act(async () => {});
}
export const filterField = () =>
  (screen.queryAllByRole("searchbox", { name: /filter/i })[0] ??
    screen.getByRole("textbox", { name: /filter/i })) as HTMLInputElement;

const norm = (s: string | null) => (s ?? "").replace(/\s+/g, " ").trim();
export function elementWithText(text: string): HTMLElement | null {
  const all = [...document.body.querySelectorAll<HTMLElement>("*")].filter(
    (el) => norm(el.textContent) === text,
  );
  return all.find((el) => ![...el.children].some((c) => norm(c.textContent) === text)) ?? null;
}
export function tooltipOf(el: HTMLElement): string | null {
  for (let e: HTMLElement | null = el; e; e = e.parentElement) {
    const title = e.getAttribute("title");
    if (title) return title;
    const ids = e.getAttribute("aria-describedby");
    if (ids) {
      return ids
        .split(/\s+/)
        .map((id) => norm(document.getElementById(id)?.textContent ?? ""))
        .join(" ");
    }
    const description = e.getAttribute("aria-description");
    if (description) return description;
  }
  return null;
}

export const stepIdOf = (fn: unknown, call = 0, at = -1): string => {
  const calls = (fn as AnyMock).mock.calls;
  const args = calls[call] as unknown[];
  return args[at < 0 ? args.length + at : at] as string;
};

export const alertWith = async (text: string) => {
  await waitFor(() =>
    expect(screen.getAllByRole("alert").some((a) => norm(a.textContent).includes(text))).toBe(true),
  );
  return screen
    .getAllByRole("alert")
    .find((a) => norm(a.textContent).includes(text)) as HTMLElement;
};

export async function outputLog(): Promise<HTMLElement> {
  const now = screen.queryByRole("log", { name: /output/i });
  if (now) return now;
  fireEvent.click(await screen.findByRole("button", { name: "Show output" }));
  return screen.findByRole("log", { name: /output/i });
}

export const repoStateCalls = () => vi.mocked(scm.gitRepoState).mock.calls.length;
