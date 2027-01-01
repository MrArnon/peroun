import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mocks, resetApi } from "../workspace/helpers";
import {
  ADDRESS,
  deferred,
  ENDING_SOON,
  has,
  LINUX_LINE,
  MAC_LINE,
  MISSING,
  OK,
  renderPanel,
  SEARCHED,
  type Status,
  TOO_OLD,
  WINDOWS_LINE,
} from "./helpers";

const os = vi.hoisted(() => ({ name: "mac" as "mac" | "windows" | "linux" }));

vi.mock("../../src/ui/platform", () => ({ osName: () => os.name }));
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

let writeText: ReturnType<typeof vi.fn>;

beforeEach(() => {
  os.name = "mac";
  resetApi();
  mocks.nodeStatus = vi.fn().mockResolvedValue(MISSING);
  localStorage.clear();
  writeText = vi.fn().mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const click = (el: HTMLElement) =>
  act(() => {
    fireEvent.click(el);
  });

test("ok_shows_nothing", async () => {
  for (const where of ["start", "settings"] as const) {
    const { container } = await renderPanel(where, OK);
    expect(container, where).toBeEmptyDOMElement();
    cleanup();
  }
});

test("missing_shows_the_guide", async () => {
  await renderPanel("start", MISSING);
  expect(screen.getByText(has("Node.js is needed"))).toBeInTheDocument();
  expect(
    screen.getByText(has("Install the current long-term support release:")),
  ).toBeInTheDocument();
  expect(screen.getByText(has(MAC_LINE))).toBeInTheDocument();
  expect(screen.queryByText(has(WINDOWS_LINE))).toBeNull();
  expect(screen.queryByText(has(LINUX_LINE))).toBeNull();
  expect(screen.getByRole("button", { name: "Copy the install command" })).toBeInTheDocument();
  expect(screen.getByText(has("Official downloads:"))).toBeInTheDocument();
  expect(screen.getByText(has(ADDRESS))).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Copy the address" })).toBeInTheDocument();
  expect(screen.queryByRole("link")).toBeNull();
  expect(document.querySelector("a")).toBeNull();
  expect(screen.queryByText(has("Found:"))).toBeNull();
});

test("too_old_names_the_version", async () => {
  await renderPanel("start", TOO_OLD);
  expect(screen.getByText(has("Node.js 22 or later is needed"))).toBeInTheDocument();
  expect(screen.getByText(has("Found: 20.11.1 at /fake/bin/node"))).toBeInTheDocument();
  expect(screen.queryByText(has("Node.js is needed"))).toBeNull();
});

test("ending_soon_only_in_settings", async () => {
  const start = await renderPanel("start", ENDING_SOON);
  expect(start.container).toBeEmptyDOMElement();
  cleanup();

  await renderPanel("settings", ENDING_SOON);
  expect(
    screen.getByText(has("This Node.js stops getting security fixes on 30 April 2027")),
  ).toBeInTheDocument();
  expect(screen.getByText(has("Found: 22.9.0 at /fake/bin/node"))).toBeInTheDocument();
});

test("copy_buttons_copy", async () => {
  await renderPanel("start", MISSING);
  click(screen.getByRole("button", { name: "Copy the install command" }));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith(MAC_LINE));
  click(screen.getByRole("button", { name: "Copy the address" }));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith(ADDRESS));
  expect(writeText).toHaveBeenCalledTimes(2);
});

test("linux_has_no_copy_for_the_line", async () => {
  os.name = "linux";
  await renderPanel("start", MISSING);
  expect(screen.getByText(has(LINUX_LINE))).toBeInTheDocument();
  expect(screen.queryByText(has(MAC_LINE))).toBeNull();
  expect(screen.queryByText(has(WINDOWS_LINE))).toBeNull();
  expect(screen.queryByRole("button", { name: "Copy the install command" })).toBeNull();
  click(screen.getByRole("button", { name: "Copy the address" }));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith(ADDRESS));
});

test("windows_line", async () => {
  os.name = "windows";
  await renderPanel("start", MISSING);
  expect(screen.getByText(has(WINDOWS_LINE))).toBeInTheDocument();
  expect(screen.queryByText(has(MAC_LINE))).toBeNull();
  expect(screen.queryByText(has(LINUX_LINE))).toBeNull();
  click(screen.getByRole("button", { name: "Copy the install command" }));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith(WINDOWS_LINE));
});

async function checkAgain(first: Status, next: Status) {
  const answer = deferred<Status>();
  mocks.nodeStatus = vi.fn(() => answer.promise);
  await renderPanel("start", first);
  click(screen.getByRole("button", { name: "Check again" }));
  expect(mocks.nodeStatus).toHaveBeenCalledWith(true);
  const pending = screen.getByRole("button", { name: "Checking…" });
  expect(pending).toBeDisabled();
  expect(screen.queryByRole("button", { name: "Check again" })).toBeNull();
  await act(async () => {
    answer.resolve(next);
    await answer.promise;
  });
}

test("check_again_rechecks", async () => {
  await checkAgain(MISSING, MISSING);
  await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Still not found"));
  expect(screen.getByRole("button", { name: "Check again" })).toBeEnabled();
  expect(screen.queryByRole("button", { name: "Checking…" })).toBeNull();
});

test("check_again_still_old", async () => {
  await checkAgain(TOO_OLD, TOO_OLD);
  await waitFor(() =>
    expect(screen.getByRole("status")).toHaveTextContent("Still Node.js 20.11.1"),
  );
  expect(screen.getByRole("status")).not.toHaveTextContent("Still not found");
  expect(screen.getByRole("button", { name: "Check again" })).toBeEnabled();
});

test("the_folders_are_listed", async () => {
  await renderPanel("start", MISSING);
  const fold = screen.getByText(has("Looked in 3 folders"));
  for (const folder of SEARCHED) {
    const shown = screen.queryByText(has(folder));
    if (shown) expect(shown, `${folder} hidden until unfolded`).not.toBeVisible();
  }
  click(fold);
  for (const folder of SEARCHED) {
    await waitFor(() => expect(screen.getByText(has(folder))).toBeVisible());
  }
});
