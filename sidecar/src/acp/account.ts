// An agent's sign-in state, its own sign-in and its sign-out, each on a short-lived process.
import type { AgentLaunch } from "../protocol.js";

export type AuthState =
  "authenticated" | "unauthenticated" | "notRequired" | "unknown" | "notDeclared" | "notChecked";

export type AuthStatus = { state: AuthState; account: string | null };

export async function authStatus(_agent: AgentLaunch, _cwd: string): Promise<AuthStatus> {
  return { state: "notDeclared", account: null };
}

export async function signIn(_agent: AgentLaunch, _cwd: string, _methodId: string): Promise<void> {
  throw new Error("Signing in here is not available yet");
}

export async function logout(_agent: AgentLaunch, _cwd: string): Promise<{ supported: boolean }> {
  return { supported: false };
}
