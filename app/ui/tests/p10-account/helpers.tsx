// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, fireEvent, waitFor, within } from "@testing-library/react";
import { expect, type Mock, vi } from "vitest";

export type AccountState = "signedIn" | "signedOut" | "unknown" | "notChecked";
export type AccountKind = "subscription" | "organization" | "console" | "key" | null;
export type AccountEvent = {
  loginId: string;
  phase: "url" | "done" | "failed" | "fallback" | "codeRefused";
  url?: string;
  noBrowser?: boolean;
  message?: string;
  ptyId?: string;
};

type Shared = { fns: Record<string, Mock>; listeners: Set<(e: AccountEvent) => void> };

// Kept on the global object so a suite that resets its modules still reads the same mocks.
const holder = globalThis as { __perounAccountMocks?: Shared };
holder.__perounAccountMocks ??= { fns: {}, listeners: new Set() };
const shared: Shared = holder.__perounAccountMocks;

export const account: Record<string, Mock> = shared.fns;
export const accountListeners = shared.listeners;

const fixtures: string = fileURLToPath(
  new URL("../../../../fixtures/release-1-1/account/", import.meta.url),
);
const login = JSON.parse(readFileSync(`${fixtures}login-subscription.json`, "utf8")) as {
  lines: string[];
};

export const ADDRESS: string = login.lines.find((l) => l.startsWith("https://")) ?? "";
export const ADDRESS_HOST = "example.invalid";
export const LOGIN_ID = "login-fake-1";
export const ROUTED_HOST = "gateway.example.invalid";
export const FALLBACK = { ptyId: "pty-fake-fallback", title: "Sign in: fake-agent" };

export const CHOICES = [
  { id: "fake-subscription", label: "Subscription account" },
  { id: "fake-sso", label: "Organization account (SSO)" },
  { id: "fake-console", label: "Developer console account" },
];

export const status = (
  state: AccountState,
  kind: AccountKind = null,
  routed: string | null = null,
) => ({ state, kind, routed });

export const NAMES = [
  "accountAuthStatus",
  "accountSignInChoices",
  "accountSignIn",
  "accountSignInCancel",
  "accountSignInTerminal",
  "profilesDefaultGet",
  "profilesDefaultSet",
  "accountSignOut",
  "onAccountSignIn",
  "accountSignInCode",
  "accountSignInTabCode",
  "accountSignInTabState",
];

export const resetAccount = () => {
  accountListeners.clear();
  account.accountAuthStatus = vi.fn().mockResolvedValue(status("signedOut"));
  account.accountSignInChoices = vi.fn().mockResolvedValue(CHOICES);
  account.accountSignIn = vi.fn().mockResolvedValue({ loginId: LOGIN_ID });
  account.accountSignInCancel = vi.fn().mockResolvedValue(undefined);
  account.accountSignInTerminal = vi.fn().mockResolvedValue(FALLBACK);
  account.profilesDefaultGet = vi.fn().mockResolvedValue("inherit");
  account.profilesDefaultSet = vi.fn().mockResolvedValue(undefined);
  account.accountSignOut = vi.fn().mockResolvedValue({ supported: true, done: true });
  account.accountSignInCode = vi.fn().mockResolvedValue(undefined);
  account.accountSignInTabCode = vi.fn().mockResolvedValue(undefined);
  account.accountSignInTabState = vi.fn().mockRejectedValue("Not available yet");
  account.onAccountSignIn = vi.fn((cb: (e: AccountEvent) => void) => {
    accountListeners.add(cb);
    return () => {
      accountListeners.delete(cb);
    };
  });
};

export const accountApiMock = () => {
  resetAccount();
  const api: Record<string, (...args: unknown[]) => unknown> = {};
  for (const name of NAMES) api[name] = (...args: unknown[]) => account[name]?.(...args);
  api.agentsAccountRows = () => account.agentsAccountRows?.() ?? Promise.resolve([]);
  return api;
};

export const emit = (event: AccountEvent) =>
  act(() => {
    for (const cb of [...accountListeners]) cb(event);
  });

export const flush = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)));

export const pageText = (root: Element = document.body) =>
  (root.textContent ?? "").replace(/\s+/g, " ");

export const waitText = (text: string, root?: Element) =>
  waitFor(() => expect(pageText(root)).toContain(text));

// Picks an option of a select, or a radio button, by its name.
export const pick = (root: HTMLElement, name: RegExp): void => {
  const option = within(root)
    .queryAllByRole("option")
    .find((o) => name.test((o.textContent ?? "").trim())) as HTMLOptionElement | undefined;
  if (option) {
    const select = option.closest("select");
    if (!select) throw new Error("an option outside a select");
    fireEvent.change(select, { target: { value: option.value } });
    return;
  }
  const radio = within(root).queryAllByRole("radio", { name })[0];
  if (!radio) throw new Error(`no option or radio named ${name}`);
  fireEvent.click(radio);
};

// What the form shows as chosen: each select's chosen option and each checked radio.
export const chosen = (root: HTMLElement): string[] => [
  ...Array.from(root.querySelectorAll("select")).map(
    (s) => s.selectedOptions[0]?.textContent?.trim() ?? "",
  ),
  ...within(root)
    .queryAllByRole("radio")
    .filter((r) => (r as HTMLInputElement).checked)
    .map((r) => r.getAttribute("aria-label") ?? r.closest("label")?.textContent?.trim() ?? ""),
];

// The one profile name an element's nearest row holds.
export const owner = (el: Element, names: string[]): string | null => {
  for (let at: Element | null = el; at; at = at.parentElement) {
    const text = at.textContent ?? "";
    const held = names.filter((n) => text.includes(n));
    if (held.length === 1) return held[0];
    if (held.length > 1) return null;
  }
  return null;
};
