import { emit } from "@tauri-apps/api/event";
import type { AccountChoice, AccountStatus } from "../agent-types";
import type { Preview } from "../api";

/** The default agent's account, the stored default connection and the terminal hook entries. */
export type Release11ExtraFake = {
  account?: {
    status: Record<string, AccountStatus>;
    choices: AccountChoice[];
    defaultId: string;
    /** The address a sign-in waits on. */
    url: string;
    /** A sent code is refused; else it signs the connection in. */
    refuse?: boolean;
  };
  hooks?: { on: boolean; others: boolean; adding: Preview; removing: Preview };
};

type Args = Record<string, unknown>;

const UNKNOWN: AccountStatus = { state: "unknown", kind: null, routed: null };

/** Answers the account and hook commands from `fake`, else `notHandled`. */
export function makeRelease11ExtraCommand(fake: Release11ExtraFake, notHandled: unknown) {
  let logins = 0;
  let pending: boolean | null = null;
  // One waiting sign-in per connection, as the core keeps it.
  const waiting = new Map<string, string>();
  const ofLogin = (loginId: string) => [...waiting].find(([, id]) => id === loginId)?.[0] ?? null;
  const send = (loginId: string, phase: string, ms: number) =>
    setTimeout(() => {
      emit("account-sign-in", { loginId, phase }).catch(() => {});
    }, ms);
  return (cmd: string, args: Args): unknown => {
    const account = fake.account;
    const hooks = fake.hooks;
    if (account)
      switch (cmd) {
        case "account_auth_status":
          return account.status[String(args.connection)] ?? UNKNOWN;
        case "account_sign_in_choices":
          return account.choices;
        case "account_sign_in": {
          const connection = String(args.connection);
          const kept = waiting.get(connection);
          if (kept) return { loginId: kept };
          const loginId = `demo-login-${++logins}`;
          waiting.set(connection, loginId);
          // The core answers with the run's id before the program prints its address.
          setTimeout(() => {
            emit("account-sign-in", { loginId, phase: "url", url: account.url }).catch(() => {});
          }, 60);
          return { loginId };
        }
        case "account_sign_in_cancel": {
          const connection = ofLogin(String(args.loginId));
          if (connection) waiting.delete(connection);
          return null;
        }
        case "account_sign_in_code": {
          const loginId = String(args.loginId);
          const connection = ofLogin(loginId);
          if (!connection) throw new Error("The sign-in is not waiting for a code.");
          if (account.refuse) {
            send(loginId, "codeRefused", 400);
            return null;
          }
          waiting.delete(connection);
          account.status[connection] = { state: "signedIn", kind: "subscription", routed: null };
          send(loginId, "done", 400);
          return null;
        }
        case "account_sign_out": {
          const connection = String(args.connection);
          account.status[connection] = { state: "signedOut", kind: null, routed: null };
          return { supported: true, done: true };
        }
        case "profiles_default_get":
          return account.defaultId;
        case "profiles_default_set":
          account.defaultId = String(args.id);
          return null;
      }
    if (hooks)
      switch (cmd) {
        case "notify_hooks_state":
          return { on: hooks.on, others: hooks.others };
        case "notify_hooks_preview":
          pending = Boolean(args.on);
          return pending ? hooks.adding : hooks.removing;
        case "notify_hooks_apply":
          if (pending !== null) hooks.on = pending;
          pending = null;
          return null;
        case "notify_others_set":
          hooks.others = Boolean(args.on);
          return null;
      }
    return notHandled;
  };
}
