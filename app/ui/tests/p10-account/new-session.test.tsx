import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { account, resetAccount } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () => (await import("./helpers")).accountApiMock());

await import("../../src/api");
// The mock is made, and reset, on first import; made here, before a test sets its answers.
await import("../../src/profiles/accountApi");

const PROFILES = [
  {
    id: "inherit",
    name: "Use my settings",
    kind: { type: "inherit" },
    models: null,
    hasSecret: false,
  },
  {
    id: "g1",
    name: "Work gateway",
    kind: { type: "gateway", baseUrl: "https://gateway.example.test" },
    models: null,
    hasSecret: false,
  },
  {
    id: "a1",
    name: "Fake subscription",
    kind: { type: "account", signIn: "subscription" },
    models: null,
    hasSecret: false,
  },
];

const openDialog = async () => {
  const App = (await import("../../src/App")).default;
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/alpha" });
  return dialog;
};

const profileField = (dialog: HTMLElement) =>
  within(dialog).getByRole("combobox", { name: "Profile" }) as HTMLSelectElement;

beforeEach(() => {
  resetApi();
  resetAccount();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.knownRepos.mockResolvedValue(["/work/alpha"]);
  mocks.profilesList.mockResolvedValue(PROFILES);
  mocks.profilesDefaultGet = account.profilesDefaultGet;
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("new_session_starts_on_the_default", async () => {
  account.profilesDefaultGet.mockResolvedValue("a1");
  let dialog = await openDialog();
  await waitFor(() => expect(profileField(dialog).value).toBe("a1"));
  expect(
    within(profileField(dialog)).getByRole("option", { name: "Fake subscription" }),
  ).toBeInTheDocument();
  cleanup();
  localStorage.clear();

  account.profilesDefaultGet.mockResolvedValue("g1");
  dialog = await openDialog();
  await waitFor(() => expect(profileField(dialog).value).toBe("g1"));
  cleanup();
  localStorage.clear();

  account.profilesDefaultGet.mockResolvedValue("gone-fake-9");
  dialog = await openDialog();
  await waitFor(() => expect(account.profilesDefaultGet).toHaveBeenCalled());
  await waitFor(() => expect(profileField(dialog).value).toBe("inherit"));
});
