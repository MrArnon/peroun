// The default agent's own account; only lazy code imports these.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AccountChoice,
  AccountSignInEvent,
  AccountStatus,
  AgentAccountRow,
  SignInTabState,
  TerminalOpened,
} from "../agent-types";

// `during`: a sign-in waits, so the status always runs. `check`: an agent connection's program
// may run unasked only once consented.
export const accountAuthStatus = (connection: string, during?: boolean, check?: boolean) =>
  invoke<AccountStatus>("account_auth_status", {
    connection,
    ...(during === undefined ? {} : { during }),
    ...(check === undefined ? {} : { check }),
  });
export const accountSignInChoices = (connection: string) =>
  invoke<AccountChoice[]>("account_sign_in_choices", { connection });
export const accountSignIn = (connection: string, choiceId: string) =>
  invoke<{ loginId: string }>("account_sign_in", { connection, choiceId });
export const accountSignInCancel = (loginId: string) =>
  invoke<void>("account_sign_in_cancel", { loginId });
export const accountSignInCode = (loginId: string, code: string) =>
  invoke<void>("account_sign_in_code", { loginId, code });
export const accountSignInTabCode = (ptyId: string, code: string) =>
  invoke<void>("account_sign_in_tab_code", { ptyId, code });
export const accountSignInTabState = (ptyId: string) =>
  invoke<SignInTabState>("account_sign_in_tab_state", { ptyId });
export const accountSignInTerminal = (connection: string, choiceId: string | null) =>
  invoke<TerminalOpened>("account_sign_in_terminal", { connection, choiceId });
export const accountSignOut = (connection: string) =>
  invoke<{ supported: boolean; done: boolean }>("account_sign_out", { connection });
export const agentsAccountRows = () => invoke<AgentAccountRow[]>("agents_account_rows");
export const agentsOwnSignIn = (id: string) => invoke<TerminalOpened>("agents_own_sign_in", { id });
export const profilesDefaultGet = () => invoke<string>("profiles_default_get");
export const profilesDefaultSet = (id: string) => invoke<void>("profiles_default_set", { id });

// Answers a remover; one registered before the listener is ready still stops it.
export function onAccountSignIn(cb: (e: AccountSignInEvent) => void): () => void {
  let stop: (() => void) | null = null;
  let stopped = false;
  void listen<AccountSignInEvent>("account-sign-in", (e) => cb(e.payload)).then((un) => {
    if (stopped) un();
    else stop = un;
  });
  return () => {
    stopped = true;
    stop?.();
  };
}
