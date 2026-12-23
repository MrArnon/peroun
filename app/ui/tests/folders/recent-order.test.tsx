import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../src/App";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

beforeEach(() => {
  resetApi();
  localStorage.clear();
  mocks.chooseFolder = vi.fn().mockResolvedValue(null);
});

afterEach(cleanup);

test("recent_folders_come_first_without_duplicates", async () => {
  localStorage.setItem("peroun.recentFolders", JSON.stringify(["/work/r2", "/work/alpha"]));
  mocks.knownRepos.mockResolvedValue(["/work/alpha", "/work/beta"]);
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "New session" }));
  const dialog = await screen.findByRole("dialog", { name: "New session" });
  await within(dialog).findByRole("option", { name: "/work/beta" });

  const names = within(within(dialog).getByRole("combobox", { name: "Repository" }))
    .getAllByRole("option")
    .map((o) => o.textContent);
  expect(names.filter((n) => n?.startsWith("/work/"))).toEqual([
    "/work/r2",
    "/work/alpha",
    "/work/beta",
  ]);
});
