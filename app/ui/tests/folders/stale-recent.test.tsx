import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const KEY = "peroun.recentFolders";

beforeEach(() => {
  resetApi();
  localStorage.clear();
  mocks.knownRepos.mockResolvedValue(["/work/alpha", "/work/beta"]);
  mocks.chooseFolder = vi.fn().mockResolvedValue(null);
  mocks.usableFolders = vi.fn(async (paths: string[]) => paths.filter((p) => p !== "/work/gone"));
});

afterEach(cleanup);

const open = async () => {
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/beta" });
  return dialog;
};

test("stale_recent_folder_is_not_listed_or_default", async () => {
  localStorage.setItem(KEY, JSON.stringify(["/work/gone", "/work/r2"]));
  const dialog = await open();
  const repo = within(dialog).getByRole("combobox", { name: "Repository" });

  await waitFor(() =>
    expect(within(dialog).queryByRole("option", { name: "/work/gone" })).toBeNull(),
  );
  expect(repo).toHaveValue("/work/r2");
  expect(mocks.usableFolders).toHaveBeenCalledWith(["/work/gone", "/work/r2"]);
});

test("stale_recent_folder_is_pruned_from_storage", async () => {
  localStorage.setItem(KEY, JSON.stringify(["/work/gone", "/work/r2"]));
  await open();

  await waitFor(() => expect(JSON.parse(localStorage.getItem(KEY) ?? "[]")).toEqual(["/work/r2"]));
});
