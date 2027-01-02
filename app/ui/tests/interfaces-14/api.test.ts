import type { ComponentProps } from "react";
import { afterEach, expect, test, vi } from "vitest";
import type { AgentAccountRow, ChooserFocus } from "../../src/agent-types";
import type { ProfileKind } from "../../src/api";
import type AccountSignIn from "../../src/profiles/AccountSignIn";
import type SignInGuide from "../../src/profiles/SignInGuide";

const tauri = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

afterEach(() => vi.clearAllMocks());

type Equal<A, B> =
  (<G>() => G extends A ? 1 : 2) extends <G>() => G extends B ? 1 : 2 ? true : false;
type Expect<T extends true> = T;
type Optional<T, K extends keyof T> = Partial<Pick<T, K>> extends Pick<T, K> ? true : false;
type SignInProps = ComponentProps<typeof AccountSignIn>;
type GuideProps = ComponentProps<typeof SignInGuide>;

type Checks = [
  Expect<Equal<NonNullable<SignInProps["place"]>, "row" | "card" | "form" | "list">>,
  Expect<Optional<SignInProps, "connection">>,
  Expect<Equal<NonNullable<SignInProps["connection"]>, string>>,
  Expect<Optional<SignInProps, "own">>,
  Expect<Equal<NonNullable<SignInProps["own"]>, string>>,
  Expect<Optional<SignInProps, "focus">>,
  Expect<Equal<NonNullable<SignInProps["focus"]>, ChooserFocus>>,
  Expect<Optional<SignInProps, "onNewConnection">>,
  Expect<Equal<NonNullable<SignInProps["onNewConnection"]>, (agent: string) => void>>,
  Expect<Optional<GuideProps, "own">>,
  Expect<Equal<NonNullable<GuideProps["own"]>, { step: string | null }>>,
  Expect<Optional<GuideProps, "agent">>,
  Expect<Equal<NonNullable<GuideProps["agent"]>, string>>,
  Expect<
    Equal<
      ChooserFocus,
      { to: "default" } | { to: "connection"; id: string } | { to: "agent"; id: string }
    >
  >,
];

type Wrapper = (...args: unknown[]) => Promise<unknown>;

const accountApi = async (name: string): Promise<Wrapper> => {
  const module = (await import("../../src/profiles/accountApi")) as unknown as Record<
    string,
    unknown
  >;
  if (typeof module[name] !== "function") throw new Error(`accountApi does not export ${name}`);
  return module[name] as Wrapper;
};

// The command a wrapper invokes, what it sends, and what it hands back.
async function invoked(name: string, args: unknown[], answer: unknown = null) {
  const run = await accountApi(name);
  tauri.invoke.mockReset().mockResolvedValue(answer);
  const result = await run(...args);
  expect(tauri.invoke, name).toHaveBeenCalledTimes(1);
  const [command, payload] = tauri.invoke.mock.calls[0] as [string, Record<string, unknown>?];
  return { command, payload: payload ?? {}, result };
}

const FOLDER_ROW: AgentAccountRow = {
  id: "codex-acp",
  command: "codex-acp",
  kind: "folder",
  ready: false,
  missing: "codex",
  unavailable: null,
  why: "It keeps its sign-in in a folder Peroun gives it, so it can have more than one account.",
  step: null,
  signOut: null,
};

const OWN_ROW: AgentAccountRow = {
  id: "copilot",
  command: "copilot",
  kind: "own",
  ready: true,
  missing: null,
  unavailable: null,
  why: "Fake reason.",
  step: null,
  signOut: "Run the fake sign-out.",
};

test("the_kind_type_and_rows_call", async () => {
  const kind: ProfileKind = { type: "agentAccount", agent: "codex-acp" };
  const agentOf = (k: ProfileKind): string | null => (k.type === "agentAccount" ? k.agent : null);
  expect(agentOf(kind)).toBe("codex-acp");

  const rows: AgentAccountRow[] = [FOLDER_ROW, OWN_ROW];
  let call = await invoked("agentsAccountRows", [], rows);
  expect(call.command).toBe("agents_account_rows");
  expect(call.payload).toEqual({});
  expect(call.result).toStrictEqual(rows);

  const status = { state: "signedOut", account: null };
  call = await invoked("accountAuthStatus", ["agent-fake-1", undefined, true], status);
  expect(call.command).toBe("account_auth_status");
  expect(call.payload).toEqual({ connection: "agent-fake-1", check: true });
  expect(call.result).toStrictEqual(status);
  call = await invoked("accountAuthStatus", ["agent-fake-1", false, false]);
  expect(call.payload).toEqual({ connection: "agent-fake-1", during: false, check: false });
  call = await invoked("accountAuthStatus", ["inherit"]);
  expect(call.payload).toEqual({ connection: "inherit" });
  expect(call.payload.check).toBeUndefined();
});

test("the_own_sign_in_call", async () => {
  const checks: Checks = [
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
    true,
  ];
  expect(checks.every(Boolean), "the prop and focus types").toBe(true);

  const opened = { ptyId: "pty-fake-own-1", title: "Sign in: copilot", login: false };
  const call = await invoked("agentsOwnSignIn", ["copilot"], opened);
  expect(call.command).toBe("agents_own_sign_in");
  expect(call.payload).toStrictEqual({ id: "copilot" });
  expect(call.result).toStrictEqual(opened);

  const focus: ChooserFocus[] = [
    { to: "default" },
    { to: "connection", id: "agent-fake-1" },
    { to: "agent", id: "copilot" },
  ];
  expect(focus.map((f) => f.to)).toEqual(["default", "connection", "agent"]);
});
