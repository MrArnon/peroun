import { cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { chooseWhere } from "../helpers/chooser";
import { account, flush, resetAccount, status, waitText } from "../p10-account/helpers";
import { choose, dialog, signInButton, T } from "../p11-sign-in/harness";
import { body, click, expectFolded, renderSettings, toggle } from "../p12-settings/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/accountApi", async () =>
  (await import("../p10-account/helpers")).accountApiMock(),
);

beforeEach(() => {
  resetApi();
  resetAccount();
  account.accountAuthStatus.mockResolvedValue(status("signedOut"));
  localStorage.clear();
  sessionStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("a_sign_in_in_settings_survives_a_fold_end_to_end", async () => {
  await renderSettings();
  const connections = body("Connections");
  await waitFor(() => expect(signInButton(connections)).not.toBeNull());
  await waitText("Not signed in", connections);

  // The panel is drawn over the page; the row that owns the sign-in sits in the category.
  const row = (signInButton(connections) as HTMLElement).closest("li") as HTMLElement;
  expect(connections.contains(row)).toBe(true);
  await click(signInButton(connections) as HTMLElement);
  await chooseWhere();
  await screen.findByRole("dialog");
  await choose();
  await waitText(T.waiting, dialog());
  expect(account.accountSignIn).toHaveBeenCalledTimes(1);
  const waiting = dialog();

  await click(toggle("Connections"));
  expectFolded(["Connections"]);
  await flush();
  expect(waiting.isConnected, "the waiting panel is kept while folded").toBe(true);
  expect(row.isConnected, "the owning row stays mounted while folded").toBe(true);
  expect(body("Connections").contains(row)).toBe(true);
  expect(account.accountSignInCancel).not.toHaveBeenCalled();

  await click(toggle("Connections"));
  expectFolded([]);
  await flush();
  expect(dialog()).toBe(waiting);
  expect(within(waiting).getByText(T.waiting)).toBeVisible();
  expect(account.accountSignInCancel).not.toHaveBeenCalled();
  expect(account.accountSignIn).toHaveBeenCalledTimes(1);
});
