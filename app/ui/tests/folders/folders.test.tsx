import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const RECENT_KEY = "peroun.recentFolders";

beforeEach(() => {
  resetApi();
  localStorage.clear();
  mocks.knownRepos.mockResolvedValue(["/work/alpha", "/work/beta"]);
  mocks.chooseFolder = vi.fn().mockResolvedValue(null);
});

afterEach(cleanup);

const openDialog = async () => {
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/alpha" });
  return dialog;
};

const optionNames = (dialog: HTMLElement) =>
  within(within(dialog).getByRole("combobox", { name: "Repository" }))
    .getAllByRole("option")
    .map((o) => o.textContent);

const recent = (): string[] => JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");

test("choose_folder_selects_result", async () => {
  const dialog = await openDialog();
  mocks.chooseFolder.mockResolvedValue("/work/picked");

  fireEvent.click(within(dialog).getByRole("button", { name: "Choose folder…" }));

  await within(dialog).findByRole("option", { name: "/work/picked" });
  await waitFor(() =>
    expect(within(dialog).getByRole("combobox", { name: "Repository" })).toHaveValue(
      "/work/picked",
    ),
  );
  expect(mocks.chooseFolder).toHaveBeenCalledTimes(1);
});

test("cancelled_dialog_changes_nothing", async () => {
  localStorage.setItem(RECENT_KEY, JSON.stringify(["/work/beta"]));
  const dialog = await openDialog();
  const repo = within(dialog).getByRole("combobox", { name: "Repository" });
  const valueBefore = (repo as HTMLSelectElement).value;
  const optionsBefore = optionNames(dialog);
  mocks.chooseFolder.mockResolvedValue(null);

  fireEvent.click(within(dialog).getByRole("button", { name: "Choose folder…" }));
  await waitFor(() => expect(mocks.chooseFolder).toHaveBeenCalledTimes(1));

  expect((repo as HTMLSelectElement).value).toBe(valueBefore);
  expect(optionNames(dialog)).toEqual(optionsBefore);
  expect(recent()).toEqual(["/work/beta"]);
});

test("chosen_folder_joins_recent", async () => {
  localStorage.setItem(RECENT_KEY, JSON.stringify(["/work/beta", "/work/old"]));
  const dialog = await openDialog();
  mocks.chooseFolder.mockResolvedValue("/work/picked");

  fireEvent.click(within(dialog).getByRole("button", { name: "Choose folder…" }));

  await waitFor(() => expect(recent()).toEqual(["/work/picked", "/work/beta", "/work/old"]));

  mocks.chooseFolder.mockResolvedValue("/work/beta");
  fireEvent.click(within(dialog).getByRole("button", { name: "Choose folder…" }));
  await waitFor(() => expect(recent()).toEqual(["/work/beta", "/work/picked", "/work/old"]));
});
