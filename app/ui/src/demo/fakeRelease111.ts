import { emit } from "@tauri-apps/api/event";
import type { AccountStatus, SignInTabState } from "../agent-types";
import type { Release11ExtraFake } from "./fakeRelease11Extra";

/** The 1.1.1 commands: the sign-in terminal and its code, and an MCP server's sign-in tab. */
export type Release111Fake = {
  /** The terminal route of a sign-in: the tab's title, whether it runs the login, its output. */
  signInTab?: { title: string; login: boolean; text: string; url: string };
  /** What an MCP server's sign-in tab prints. */
  mcpLogin?: { text: string };
};

type Args = Record<string, unknown>;
type Tab = { title: string; shown: boolean; text: string; connection?: string; wrote: boolean };

const SIGNED_IN: AccountStatus = { state: "signedIn", kind: "subscription", routed: null };

const b64 = (text: string) => btoa(String.fromCharCode(...new TextEncoder().encode(text)));

/** Answers the 1.1.1 commands from `fake`, else `notHandled`; `account` is the run route's. */
export function makeRelease111Command(
  fake: Release111Fake,
  account: Release11ExtraFake["account"],
  notHandled: unknown,
) {
  const tabs = new Map<string, Tab>();
  let opened = 0;
  const out = (id: string, text: string) =>
    emit("pty-data", { id, dataBase64: b64(text) }).catch(() => {});
  const open = (title: string, text: string, connection?: string) => {
    const ptyId = `demo-sign-in-tab-${++opened}`;
    tabs.set(ptyId, { title, shown: false, text, connection, wrote: false });
    return ptyId;
  };
  const liveTab = (connection: string) =>
    [...tabs].find(([, t]) => t.connection === connection)?.[0] ?? null;

  return (cmd: string, args: Args): unknown => {
    const tab = typeof args.id === "string" ? tabs.get(args.id) : undefined;
    switch (cmd) {
      case "account_sign_in_terminal": {
        const s = fake.signInTab;
        if (!s) return notHandled;
        const connection = String(args.connection);
        // A connection whose sign-in tab still runs gets that tab again.
        const ptyId = liveTab(connection) ?? open(s.title, s.text, connection);
        return { ptyId, title: s.title, login: s.login };
      }
      case "account_sign_in_tab_state": {
        const t = tabs.get(String(args.ptyId));
        if (!t || !fake.signInTab) throw new Error("Not a sign-in tab");
        const state: SignInTabState = {
          address: fake.signInTab.login ? fake.signInTab.url : null,
          atPrompt: fake.signInTab.login && !t.wrote,
          refused: false,
          ended: false,
          code: null,
        };
        return state;
      }
      case "account_sign_in_tab_code": {
        const ptyId = String(args.ptyId);
        const t = tabs.get(ptyId);
        if (!t?.connection || t.wrote || !account) throw new Error("Paste it in the terminal");
        t.wrote = true;
        account.status[t.connection] = { ...SIGNED_IN };
        void out(ptyId, "\r\nFinishing sign-in…\r\nLogin successful.\r\n");
        return null;
      }
      case "ext_mcp_login": {
        if (!fake.mcpLogin) return notHandled;
        const name = String(args.name);
        const ptyId = open(`Sign in: ${name}`, fake.mcpLogin.text.replaceAll("$NAME", name));
        return { ptyId, hint: null, via: "login" };
      }
      case "pty_list":
        return tabs.size
          ? [...tabs].map(([id, t]) => ({
              id,
              sessionId: "",
              exited: null,
              quoting: "posix",
              title: t.title,
            }))
          : notHandled;
      case "pty_resize":
        // The core holds a tab's first output until the terminal reports its size.
        if (!tab) return notHandled;
        if (!tab.shown) {
          tab.shown = true;
          void out(String(args.id), tab.text);
        }
        return null;
      case "pty_write":
        return tab ? null : notHandled;
      case "pty_close": {
        const id = args.id;
        if (typeof id !== "string" || !tabs.has(id)) return notHandled;
        tabs.delete(id);
        // The hub reports the stopped process's end, as it does for any closed terminal.
        setTimeout(() => {
          emit("pty-exit", { id, code: null }).catch(() => {});
        }, 30);
        return null;
      }
      default:
        return notHandled;
    }
  };
}
