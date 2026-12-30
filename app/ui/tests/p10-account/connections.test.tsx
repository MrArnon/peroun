import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ProfileForm } from "../../src/profiles/ProfileForm";
import { ProfilesPanel } from "../../src/profiles/ProfilesPanel";
import { mocks, resetApi } from "../workspace/helpers";
import {
  account,
  chosen,
  owner,
  pageText,
  pick,
  ROUTED_HOST,
  resetAccount,
  status,
  waitText,
} from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => (await import("./helpers")).accountApiMock());

await import("../../src/api");
const AccountSignIn = (await import("../../src/profiles/AccountSignIn")).default;

const inherit = {
  id: "inherit",
  name: "Use my settings",
  kind: { type: "inherit" as const },
  models: null,
  hasSecret: false,
};
const gateway = {
  id: "g1",
  name: "Work gateway",
  kind: { type: "gateway" as const, baseUrl: "https://gateway.example.test" },
  models: null,
  hasSecret: false,
};
const subscription = {
  id: "a1",
  name: "Fake subscription",
  kind: { type: "account" as const, signIn: "subscription" as const },
  models: null,
  hasSecret: false,
};
const NAMES = [inherit.name, gateway.name, subscription.name];

const ROUTED_LINE = `Your agent settings send every run to ${ROUTED_HOST}; a sign-in here would not be used`;
const HINT =
  "Starts with none of your own agent settings: no memory file, commands, skills, plugins or servers of yours. The project's own files still apply.";
const REFUSED = "Not available on this system yet";

// The rows ask when Connections opens; a panel that shows them on a row's page is opened there.
const showRows = async () => {
  await screen.findByRole("button", { name: inherit.name });
  try {
    await waitFor(() => expect(account.accountAuthStatus).toHaveBeenCalledWith("inherit"), {
      timeout: 1000,
    });
  } catch {
    fireEvent.click(screen.getByRole("button", { name: inherit.name }));
    await waitFor(() => expect(account.accountAuthStatus).toHaveBeenCalledWith("inherit"));
  }
};

const markers = () =>
  screen
    .queryAllByText("Default")
    .filter((el) => !el.closest("form") && !el.closest("select") && el.tagName !== "OPTION");

const markedOwners = () => markers().map((el) => owner(el, NAMES));

const makeDefaultFor = (name: string) =>
  screen
    .queryAllByRole("button", { name: /Make default/ })
    .find((b) => owner(b, NAMES) === name || (b.getAttribute("aria-label") ?? "").includes(name));

const newForm = () => screen.findByRole("form", { name: "New profile" });

beforeEach(() => {
  resetApi();
  resetAccount();
  localStorage.clear();
  mocks.profilesList.mockResolvedValue([inherit, gateway, subscription]);
  mocks.profileSave = vi.fn().mockResolvedValue(undefined);
  mocks.profileDelete = vi.fn().mockResolvedValue(undefined);
  mocks.profilesDefaultGet = account.profilesDefaultGet;
  mocks.profilesDefaultSet = account.profilesDefaultSet;
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("a_routed_default_offers_an_account", async () => {
  account.accountAuthStatus.mockResolvedValue(status("signedOut", null, ROUTED_HOST));
  render(<AccountSignIn connection="inherit" place="row" />);
  await waitText(ROUTED_LINE);
  expect(screen.queryByRole("button", { name: /^Sign in/ })).toBeNull();
  expect(screen.getByRole("button", { name: "Add a subscription account" })).toBeEnabled();
  expect(account.accountSignInChoices).not.toHaveBeenCalled();
  cleanup();

  account.accountAuthStatus.mockImplementation(async (connection: string) =>
    connection === "inherit" ? status("signedOut", null, ROUTED_HOST) : status("signedOut"),
  );
  render(<ProfilesPanel />);
  await showRows();
  await waitText(ROUTED_LINE);
  const signIns = screen.queryAllByRole("button", { name: /^Sign in/ });
  expect(signIns.map((b) => owner(b, NAMES))).not.toContain(inherit.name);

  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Add a subscription account" }));
  });
  const form = await newForm();
  expect(screen.getByRole("heading", { name: "New profile" })).toBeVisible();
  await waitFor(() => expect(chosen(form)).toContain("Subscription account (default agent)"));
  expect(account.accountSignIn).not.toHaveBeenCalled();
});

test("the_form_offers_the_account_kind", async () => {
  render(<ProfilesPanel />);
  let form = await newForm();
  pick(form, /^Subscription account \(default agent\)$/);
  await waitText(HINT, form);
  expect(within(form).queryByLabelText(/API key/i)).toBeNull();
  expect(form.querySelector('input[type="password"]')).toBeNull();
  pick(form, /^Organization account, SSO \(default agent\)$/);
  fireEvent.change(within(form).getByLabelText(/^Name/), {
    target: { value: "Fake org account" },
  });
  await act(async () => {
    fireEvent.click(within(form).getByRole("button", { name: /save/i }));
  });
  await waitFor(() => expect(mocks.profileSave).toHaveBeenCalledTimes(1));
  expect(mocks.profileSave.mock.calls[0][0]).toMatchObject({
    name: "Fake org account",
    kind: { type: "account", signIn: "organization" },
  });
  expect(mocks.profileSave.mock.calls[0][1] || null).toBeNull();
  cleanup();

  mocks.profileSave.mockRejectedValueOnce(REFUSED);
  render(<ProfilesPanel />);
  form = await newForm();
  pick(form, /^Subscription account \(default agent\)$/);
  fireEvent.change(within(form).getByLabelText(/^Name/), {
    target: { value: "Fake refused account" },
  });
  await act(async () => {
    fireEvent.click(within(form).getByRole("button", { name: /save/i }));
  });
  await waitText(REFUSED);
  cleanup();

  const onSave = vi.fn();
  const saved = render(<ProfileForm profile={subscription} onSave={onSave} />);
  await waitText(HINT, saved.container);
  expect(saved.container.querySelector('input[type="password"]')).toBeNull();
  expect(chosen(saved.container).join(" ")).toMatch(/Subscription/);
  fireEvent.click(screen.getByRole("button", { name: /save/i }));
  expect(onSave).toHaveBeenCalledTimes(1);
  expect(onSave.mock.calls[0][0]).toMatchObject({
    id: "a1",
    kind: { type: "account", signIn: "subscription" },
  });
  expect(onSave.mock.calls[0][1] || null).toBeNull();
  expect(pageText()).not.toMatch(/Claude|Anthropic/);
});

test("the_default_is_marked_and_changed", async () => {
  account.profilesDefaultGet.mockResolvedValue("a1");
  account.profilesDefaultSet.mockImplementation(async (id: string) => {
    account.profilesDefaultGet.mockResolvedValue(id);
  });
  render(<ProfilesPanel />);
  await showRows();
  await waitFor(() => expect(markedOwners()).toEqual([subscription.name]));
  await waitFor(() => expect(makeDefaultFor(gateway.name)).toBeDefined());
  expect(makeDefaultFor(inherit.name)).toBeDefined();
  expect(makeDefaultFor(subscription.name)).toBeUndefined();

  await act(async () => {
    fireEvent.click(makeDefaultFor(gateway.name) as HTMLElement);
  });
  expect(account.profilesDefaultSet).toHaveBeenCalledWith("g1");
  await waitFor(() => expect(markedOwners()).toEqual([gateway.name]));
  expect(makeDefaultFor(subscription.name)).toBeDefined();
  expect(makeDefaultFor(gateway.name)).toBeUndefined();
  cleanup();

  account.profilesDefaultGet.mockResolvedValue("gone-fake-9");
  render(<ProfilesPanel />);
  await showRows();
  await waitFor(() => expect(markedOwners()).toEqual([inherit.name]));
  expect(makeDefaultFor(inherit.name)).toBeUndefined();
});
