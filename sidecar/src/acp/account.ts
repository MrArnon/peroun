// An agent's sign-in state, its own sign-in and its sign-out, each on a short-lived process.
import type { AgentLaunch } from "../protocol.js";
import { decodeAuthMethods, decodeCapabilities } from "./decode-common.js";
import { cut } from "./limits.js";
import { type ToolDeps, withAgent } from "./list.js";
import { TEXT } from "./types.js";

export type AuthState =
  "authenticated" | "unauthenticated" | "notRequired" | "unknown" | "notDeclared" | "notChecked";

export type AuthStatus = { state: AuthState; account: string | null };

const MAX_ACCOUNT_CHARS = 200;

type Json = Record<string, unknown>;
const isObject = (v: unknown): v is Json =>
  typeof v === "object" && v !== null && !Array.isArray(v);

const STATES: Record<string, AuthState> = {
  authenticated: "authenticated",
  unauthenticated: "unauthenticated",
  not_required: "notRequired",
};

const inRange = (c: number, lo: number, hi: number) => c >= lo && c <= hi;
const isHidden = (c: number) =>
  c < 0x20 ||
  inRange(c, 0x7f, 0x9f) ||
  c === 0x61c ||
  inRange(c, 0x200b, 0x200f) ||
  inRange(c, 0x202a, 0x202e) ||
  inRange(c, 0x2060, 0x2064) ||
  inRange(c, 0x2066, 0x2069) ||
  c === 0xfeff ||
  inRange(c, 0xe0000, 0xe007f);

/** Control, invisible-format and tag characters as `<U+XXXX>`. */
function marked(text: string): string {
  let out = "";
  for (const ch of text) {
    const c = ch.codePointAt(0) ?? 0;
    out += isHidden(c) ? `<U+${c.toString(16).toUpperCase().padStart(4, "0")}>` : ch;
  }
  return out;
}

/** The label of the first account marked active, else of the first. */
function accountOf(answer: Json): string | null {
  const accounts = Array.isArray(answer.accounts) ? answer.accounts.filter(isObject) : [];
  const chosen = accounts.find((a) => a.active === true) ?? accounts[0];
  if (chosen === undefined || typeof chosen.label !== "string" || chosen.label === "") return null;
  return marked(cut(chosen.label, MAX_ACCOUNT_CHARS));
}

export async function authStatus(
  agent: AgentLaunch,
  cwd: string,
  deps: ToolDeps = {},
): Promise<AuthStatus> {
  return withAgent(agent, cwd, deps, TEXT.cannotCheckSignIn, async ({ conn, init, timeouts }) => {
    if (!decodeCapabilities(init.agentCapabilities).authStatus)
      return { state: "notDeclared", account: null };
    const answer = await conn.request("auth/status", {}, timeouts.authStatus);
    const body = isObject(answer) ? answer : {};
    const word = typeof body.state === "string" ? body.state : "";
    return { state: STATES[word] ?? "unknown", account: accountOf(body) };
  });
}

export async function signIn(
  agent: AgentLaunch,
  cwd: string,
  methodId: string,
  deps: ToolDeps = {},
): Promise<void> {
  await withAgent(agent, cwd, deps, TEXT.signInFailed, async ({ conn, init, timeouts }) => {
    const method = decodeAuthMethods(init.authMethods).find((m) => m.id === methodId);
    if (method === undefined) throw new Error(TEXT.noSuchSignIn);
    if (method.terminal) throw new Error(TEXT.signInInTerminal);
    await conn.request("authenticate", { methodId }, timeouts.authenticate);
  });
}

export async function logout(
  agent: AgentLaunch,
  cwd: string,
  deps: ToolDeps = {},
): Promise<{ supported: boolean }> {
  return withAgent(agent, cwd, deps, TEXT.cannotSignOut, async ({ conn, init, timeouts }) => {
    if (!decodeCapabilities(init.agentCapabilities).logout) return { supported: false };
    await conn.request("logout", {}, timeouts.logout);
    return { supported: true };
  });
}
