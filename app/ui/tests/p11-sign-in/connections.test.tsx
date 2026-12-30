import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ProfilesPanel } from "../../src/profiles/ProfilesPanel";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { chosen, pick, ROUTED_HOST, status } from "../p10-account/helpers";
import { mocks } from "../workspace/helpers";
import { account, codeSpans, flush, opener, pageText, resetAll, waitText } from "./harness";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

await import("../../src/api");

const SUBSCRIPTION = "Subscription account (default agent)";
const ORGANIZATION = "Organization account, SSO (default agent)";
const FIRST =
  "Signs in to the default agent, claude, with a sign-in of its own in a folder of its own.";
const HINT =
  "Starts with none of your own agent settings: no memory file, commands, skills, plugins or servers of yours. The project's own files still apply.";

const inherit = {
  id: "inherit",
  name: "Use my settings",
  kind: { type: "inherit" as const },
  models: null,
  hasSecret: false,
};
const saved = {
  id: "a-new",
  name: "Fake new account",
  kind: { type: "account" as const, signIn: "subscription" as const },
  models: null,
  hasSecret: false,
};

const panel = () =>
  render(
    <TerminalOpener.Provider value={opener}>
      <ProfilesPanel />
    </TerminalOpener.Provider>,
  );

const newForm = () => screen.findByRole("form", { name: "New profile" });

const nothingStarted = () => {
  expect(account.accountSignIn).not.toHaveBeenCalled();
  expect(account.accountSignInChoices).not.toHaveBeenCalled();
  expect(account.accountSignInTerminal).not.toHaveBeenCalled();
  expect(opener.open).not.toHaveBeenCalled();
  for (const call of account.accountAuthStatus.mock.calls) expect(call[1]).not.toBe(true);
};

beforeEach(() => {
  resetAll();
  mocks.profilesList.mockResolvedValue([inherit]);
  mocks.profileSave = vi.fn().mockResolvedValue(undefined);
  mocks.profileDelete = vi.fn().mockResolvedValue(undefined);
  mocks.profilesDefaultGet = account.profilesDefaultGet;
  mocks.profilesDefaultSet = account.profilesDefaultSet;
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("kinds_name_the_default_agent", async () => {
  panel();
  const form = await newForm();
  const labels = [
    ...Array.from(form.querySelectorAll("option")).map((o) => (o.textContent ?? "").trim()),
    ...within(form)
      .queryAllByRole("radio")
      .map((r) => r.getAttribute("aria-label") ?? r.closest("label")?.textContent?.trim() ?? ""),
  ];
  expect(labels).toContain(SUBSCRIPTION);
  expect(labels).toContain(ORGANIZATION);
  expect(labels).not.toContain("Subscription account");
  expect(labels).not.toContain("Organization account (SSO)");

  for (const kind of [/^Subscription account \(default agent\)$/, /^Organization account, SSO/]) {
    pick(form, kind);
    await waitText(FIRST, form);
    const text = pageText(form);
    expect(text.indexOf(FIRST)).toBeGreaterThanOrEqual(0);
    expect(text.indexOf(FIRST)).toBeLessThan(text.indexOf(HINT));
    expect(codeSpans(form)).toContain("claude");
    expect(text).not.toMatch(/Claude|Anthropic/);
  }
  nothingStarted();
});

test("saving_an_account_starts_no_sign_in", async () => {
  account.accountAuthStatus.mockImplementation(async () => status("signedOut"));
  panel();
  const form = await newForm();
  pick(form, /^Subscription account \(default agent\)$/);
  fireEvent.change(within(form).getByLabelText(/^Name/), { target: { value: saved.name } });
  mocks.profilesList.mockResolvedValue([inherit, saved]);
  await act(async () => {
    fireEvent.click(within(form).getByRole("button", { name: /save/i }));
  });
  await waitFor(() => expect(mocks.profileSave).toHaveBeenCalledTimes(1));
  expect(mocks.profileSave.mock.calls[0][0]).toMatchObject({
    name: saved.name,
    kind: { type: "account", signIn: "subscription" },
  });
  await waitText(saved.name);
  if (!account.accountAuthStatus.mock.calls.some((c) => c[0] === saved.id)) {
    const rowButton = screen.queryAllByRole("button", { name: saved.name })[0];
    if (rowButton) fireEvent.click(rowButton);
  }
  await waitFor(() =>
    expect(account.accountAuthStatus.mock.calls.some((c) => c[0] === saved.id)).toBe(true),
  );
  await waitText("Not signed in");
  const owners = screen
    .getAllByRole("button", { name: /^Sign in/ })
    .map((b) => b.getAttribute("aria-describedby"))
    .map((id) => (id ? document.getElementById(id)?.textContent : null));
  expect(owners).toContain(saved.name);
  await new Promise((r) => setTimeout(r, 300));
  await flush();
  nothingStarted();
  cleanup();

  account.accountAuthStatus.mockImplementation(async (connection: string) =>
    connection === "inherit" ? status("signedOut", null, ROUTED_HOST) : status("signedOut"),
  );
  mocks.profilesList.mockResolvedValue([inherit]);
  panel();
  const add = await screen.findByRole("button", { name: "Add a subscription account" });
  await act(async () => {
    fireEvent.click(add);
  });
  const opened = await newForm();
  await waitFor(() => expect(chosen(opened)).toContain(SUBSCRIPTION));
  await new Promise((r) => setTimeout(r, 300));
  nothingStarted();
});
