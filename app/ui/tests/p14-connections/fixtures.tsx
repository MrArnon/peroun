import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect, type Mock, vi } from "vitest";
import { account, pageText } from "../p10-account/helpers";
import { mocks } from "../workspace/helpers";

export type FakeRow = {
  id: string;
  command: string;
  kind: "folder" | "own" | null;
  ready: boolean;
  missing: string | null;
  unavailable: string | null;
  why: string | null;
  step: string | null;
  signOut: string | null;
};

export const FOLDER_WHY =
  "It keeps its sign-in in a folder Peroun gives it, so it can have more than one account.";
export const COPILOT_WHY =
  "It keeps its sign-in outside any folder Peroun can give it and has no sign-in status command.";
export const SCREEN_WHY = "It has no sign-in status command and signs in only in its own screen.";
export const NOT_HERE = "Connections for this agent are not available on this system";

const row = (over: Partial<FakeRow> & { id: string }): FakeRow => ({
  command: over.id,
  kind: null,
  ready: false,
  missing: null,
  unavailable: null,
  why: null,
  step: null,
  signOut: null,
  ...over,
});

export const CODEX = row({ id: "codex-acp", kind: "folder", ready: true, why: FOLDER_WHY });
export const GEMINI = row({
  id: "gemini",
  kind: "own",
  ready: true,
  why: SCREEN_WHY,
  step: "Choose the sign-in with your account. If it starts without asking, type /auth.",
});
export const COPILOT = row({
  id: "copilot",
  kind: "own",
  ready: true,
  why: COPILOT_WHY,
  signOut: "Run `copilot`, then type /logout.",
});
export const OPENCODE = row({ id: "opencode", kind: "own", unavailable: "Not installed" });
export const VIBE = row({ id: "vibe-acp", kind: "own", missing: "vibe", why: SCREEN_WHY });
export const KIMI = row({ id: "kimi", unavailable: NOT_HERE });

// The table's order: codex-acp, gemini, copilot, opencode, qwen, vibe-acp, kimi.
export const ROWS: FakeRow[] = [CODEX, GEMINI, COPILOT, OPENCODE, VIBE, KIMI];

export const INHERIT = {
  id: "inherit",
  name: "Use my settings",
  kind: { type: "inherit" as const },
  models: null,
  hasSecret: false,
};
export const GATEWAY = {
  id: "g1",
  name: "Fake gateway",
  kind: { type: "gateway" as const, baseUrl: "https://gateway.example.test" },
  models: null,
  hasSecret: false,
};
export const SUBSCRIPTION = {
  id: "a1",
  name: "Fake subscription",
  kind: { type: "account" as const, signIn: "subscription" as const },
  models: null,
  hasSecret: false,
};

const agentConnection = (id: string, name: string, agent: string) => ({
  id,
  name,
  kind: { type: "agentAccount" as const, agent },
  models: null,
  hasSecret: false,
});

export const CODEX_ONE = agentConnection("ac1", "Fake codex account", "codex-acp");
export const CODEX_TWO = agentConnection("ac2", "Second fake codex account", "codex-acp");
export const KIMI_ONE = agentConnection("ak1", "Fake kimi account", "kimi");

export const PROFILES = [INHERIT, GATEWAY, SUBSCRIPTION, CODEX_ONE, CODEX_TWO, KIMI_ONE];
export const NAMES = PROFILES.map((p) => p.name);

export const FOLDER_LINE = "A folder of its own.";
export const OWN_LINE = "Its own sign-in, one account, in your own setup.";
export const OWN_FORM_LINE =
  "Peroun adds no connection for this agent: its sessions use its own sign-in and settings.";
export const SAVE_FIRST = "Save this connection, then sign in to it.";
export const hintFor = (command: string) =>
  `Signs in to ${command} with a sign-in of its own in a folder of its own. Starts with none of your own settings for it.`;

type Call = [string, ...unknown[]];
type Shared = { calls: Call[]; agent: { next: string } };

// On the global object, so the hoisted mocks and the tests read the same records.
const holder = globalThis as { __perounP14Connections?: Shared };
holder.__perounP14Connections ??= { calls: [], agent: { next: "codex-acp" } };
export const shared: Shared = holder.__perounP14Connections;
export const calls = shared.calls;

const HIDDEN = new Set(["then", "__esModule", "default"]);

// Every call is recorded by name; an answer nobody set resolves to nothing.
const recording = (fns: Record<string, Mock>) =>
  new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (HIDDEN.has(name)) return undefined;
        return (...args: unknown[]) => {
          calls.push([name, ...args]);
          const fn = fns[name];
          if (!fn && /^on[A-Z]/.test(name)) return () => {};
          return fn ? fn(...args) : Promise.resolve(undefined);
        };
      },
      has: (_t, name: string) => !HIDDEN.has(name),
    },
  );

export const apiMock = async () => {
  const w = await import("../workspace/helpers");
  w.createApiMock();
  return recording(w.mocks);
};

export const accountMock = async () => {
  const h = await import("../p10-account/helpers");
  h.accountApiMock();
  return recording(h.account);
};

export const resetRows = (rows: FakeRow[] = ROWS) => {
  calls.splice(0);
  shared.agent.next = "codex-acp";
  account.agentsAccountRows = vi.fn().mockResolvedValue(rows);
  account.agentsOwnSignIn = vi.fn().mockResolvedValue({ ptyId: "pty-fake-own", title: "Sign in" });
  mocks.profilesList.mockResolvedValue(PROFILES);
  mocks.profileSave = vi.fn().mockResolvedValue(undefined);
  mocks.profileDelete = vi.fn().mockResolvedValue(undefined);
  mocks.profilesDefaultGet = account.profilesDefaultGet;
  mocks.profilesDefaultSet = account.profilesDefaultSet;
};

type SignInProps = {
  connection?: string;
  own?: string;
  place?: string;
  focus?: unknown;
  onNewConnection?: (agent: string) => void;
};

// Stands in for the sign-in and chooser, which another lane owns; it shows what it was given.
export function FakeSignIn({ connection, own, place, focus, onNewConnection }: SignInProps) {
  const label = connection ?? own ?? place ?? "none";
  return (
    <span
      data-fake-sign-in=""
      data-place={place ?? ""}
      data-connection={connection ?? ""}
      data-own={own ?? ""}
      data-focus={focus ? JSON.stringify(focus) : ""}
      data-new={typeof onNewConnection === "function" ? "yes" : "no"}
    >
      {typeof onNewConnection === "function" && (
        <button type="button" onClick={() => onNewConnection(shared.agent.next)}>
          {`Fake new connection from ${label}`}
        </button>
      )}
    </span>
  );
}

export function FakePlanLimits({ connection }: { connection?: string }) {
  return <span data-plan-limits={connection ?? ""} />;
}

export type Mount = { place: string; connection: string; own: string; focus: string; new: string };

export const mounts = (root: ParentNode = document): Mount[] =>
  Array.from(root.querySelectorAll<HTMLElement>("[data-fake-sign-in]")).map((el) => ({
    place: el.dataset.place ?? "",
    connection: el.dataset.connection ?? "",
    own: el.dataset.own ?? "",
    focus: el.dataset.focus ?? "",
    new: el.dataset.new ?? "",
  }));

export const mountsWhere = (want: Partial<Mount>, root: ParentNode = document) =>
  mounts(root).filter((m) => Object.entries(want).every(([k, v]) => m[k as keyof Mount] === v));

export const codeSpans = (root: Element = document.body) =>
  Array.from(root.querySelectorAll("code")).map((c) => (c.textContent ?? "").trim());

const literal = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

// Two parts of one line, with or without the space between their elements.
export const joined = (a: string, b: string) => new RegExp(`${literal(a)}\\s*${literal(b)}`);

export const text = (root: Element = document.body) => pageText(root);

export const newForm = () => screen.findByRole("form", { name: "New profile" });

export const agentField = (root: HTMLElement) =>
  within(root).queryByRole("combobox", { name: "Agent" }) as HTMLSelectElement | null;

export const findAgentField = async (root: HTMLElement) =>
  (await within(root).findByRole("combobox", { name: "Agent" })) as HTMLSelectElement;

export const optionTexts = (select: HTMLSelectElement) =>
  Array.from(select.options).map((o) => (o.textContent ?? "").replace(/\s+/g, " ").trim());

export const optionFor = (select: HTMLSelectElement, command: string | null) => {
  const found = Array.from(select.options).find((o) => {
    const t = (o.textContent ?? "").trim();
    return command === null ? t === "Default agent" : t.startsWith(`${command},`) || t === command;
  });
  if (!found) throw new Error(`no option for ${command ?? "the default agent"}`);
  return found;
};

export const chooseAgent = async (root: HTMLElement, command: string | null) => {
  const select = await findAgentField(root);
  const option = optionFor(select, command);
  await act(async () => {
    fireEvent.change(select, { target: { value: option.value } });
  });
  await waitFor(() => expect(select.selectedOptions[0]).toBe(option));
};

// The first form field in document order.
export const firstField = (root: HTMLElement) =>
  root.querySelector("input:not([type=hidden]), select, textarea") as HTMLElement | null;

// The connection-kind control: a select, or radios, named "Connection".
export const kindChoices = (root: HTMLElement): string[] | null => {
  const select = within(root).queryByRole("combobox", { name: /^Connection/ });
  if (select) return optionTexts(select as HTMLSelectElement);
  const group =
    within(root).queryByRole("radiogroup", { name: /^Connection/ }) ??
    within(root).queryByRole("group", { name: /^Connection/ });
  if (!group) return null;
  return within(group)
    .queryAllByRole("radio")
    .map((r) => r.getAttribute("aria-label") ?? r.closest("label")?.textContent?.trim() ?? "");
};

export const groupsNamed = (root: HTMLElement, name: RegExp) => [
  ...within(root).queryAllByRole("group", { name }),
  ...Array.from(root.querySelectorAll("fieldset")).filter((f) =>
    name.test(f.querySelector("legend")?.textContent ?? ""),
  ),
];

export const saveButton = (root: HTMLElement) =>
  within(root).queryByRole("button", { name: /^save/i });

// The form that holds a Name field with this value.
export const formNamed = async (value: string) =>
  waitFor(() => {
    const field = screen
      .getAllByLabelText(/^Name/)
      .find((f) => (f as HTMLInputElement).value === value) as HTMLInputElement | undefined;
    const form = field?.closest("form");
    if (!form) throw new Error(`no form for ${value}`);
    return form as HTMLElement;
  });

// The widest element around a connection's name button that holds no other connection's name.
export const rowOf = (name: string, names: string[] = NAMES): HTMLElement => {
  const button = screen.getAllByRole("button", { name }).find((b) => !b.closest("form"));
  if (!button) throw new Error(`no row button for ${name}`);
  let row: HTMLElement = button;
  for (let at = button.parentElement; at && at !== document.body; at = at.parentElement) {
    const t = at.textContent ?? "";
    if (names.some((n) => n !== name && t.includes(n))) break;
    if (at.querySelector("form")) break;
    row = at;
  }
  return row;
};

export const precedes = (a: Element, b: Element) =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

export const rowButton = (name: string) => {
  const button = screen.getAllByRole("button", { name }).find((b) => !b.closest("form"));
  if (!button) throw new Error(`no row button for ${name}`);
  return button;
};

// A row's parts may show on the row or on its page; the page opens from the row's name.
export const shownFor = async <T,>(name: string, find: () => T | null | undefined): Promise<T> => {
  await screen.findAllByRole("button", { name });
  try {
    return await waitFor(
      () => {
        const got = find();
        if (got == null) throw new Error("not yet");
        return got;
      },
      { timeout: 1000 },
    );
  } catch {
    await act(async () => {
      fireEvent.click(rowButton(name));
    });
    return waitFor(() => {
      const got = find();
      if (got == null) throw new Error(`nothing shown for ${name}`);
      return got;
    });
  }
};

export const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 50)));

export const called = (name: string, ...args: unknown[]) =>
  calls.some(([n, ...rest]) => n === name && args.every((a, i) => rest[i] === a));
