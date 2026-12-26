import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { FolderList } from "../../src/api";
import { setDirty } from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import {
  clearDirty,
  deferred,
  dir,
  file,
  findItem,
  item,
  listCalls,
  listing,
  mount,
  openFolder,
  queryItem,
  ROOT,
  resetMocks,
  serve,
  settle,
  statusCalls,
} from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
  vi.useRealTimers();
});

const refreshButton = () => screen.getByRole("button", { name: "Refresh" });

async function started() {
  serve({ "": [dir("src"), file("README.md")], src: [file("a.ts")] });
  const view = mount();
  await findItem("README.md");
  await waitFor(() => expect(statusCalls()).toBeGreaterThan(0));
  await settle();
  return view;
}

async function expectOneMore(before: { list: number; status: number }) {
  await waitFor(() => expect(listCalls("")).toBe(before.list + 1));
  await waitFor(() => expect(statusCalls()).toBe(before.status + 1));
  await settle();
  expect(listCalls("")).toBe(before.list + 1);
  expect(statusCalls()).toBe(before.status + 1);
}

const counts = () => ({ list: listCalls(""), status: statusCalls() });

test("refresh_keeps_open_folders", async () => {
  serve({
    "": [dir("lib"), dir("src"), file("README.md")],
    lib: [file("gone.ts")],
    src: [file("a.ts")],
  });
  mount();
  await openFolder("src");
  await findItem("a.ts");
  await openFolder("lib");
  await findItem("gone.ts");
  expect(listCalls("src")).toBe(1);

  serve({
    "": [dir("src"), file("README.md")],
    lib: { error: "Fake: the folder is gone" },
    src: [file("a.ts"), file("b.ts")],
  });
  fireEvent.click(refreshButton());
  await findItem("b.ts");
  expect(listCalls("src")).toBe(2);
  expect(item("src")).toHaveAttribute("aria-expanded", "true");
  expect(item("a.ts")).toHaveAttribute("aria-level", "2");
  await waitFor(() => expect(queryItem("gone.ts")).toBeNull());
  const lib = queryItem("lib");
  if (lib) expect(lib).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByText("Fake: the folder is gone")).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Retry" })).not.toBeInTheDocument();
});

test("refreshes_on_epoch_visibility_and_saves", async () => {
  vi.useFakeTimers({ toFake: ["Date", "performance"] });
  const { rerender } = await started();

  let before = counts();
  rerender({ epoch: 1 });
  await expectOneMore(before);

  rerender({ visible: false });
  await settle();
  before = counts();
  rerender({ visible: true });
  await expectOneMore(before);

  act(() => setDirty(`${ROOT}/README.md`, true));
  await settle();
  before = counts();
  act(() => setDirty(`${ROOT}/README.md`, false));
  await expectOneMore(before);

  before = counts();
  act(() => setDirty("/fake/elsewhere/x.ts", true));
  act(() => setDirty("/fake/elsewhere/x.ts", false));
  await settle();
  expect(counts()).toEqual(before);

  before = counts();
  const gate = deferred<FolderList>();
  const base = vi.mocked(editorApi.filesList).getMockImplementation();
  let gated = true;
  vi.mocked(editorApi.filesList).mockImplementation((cwd, rel) => {
    if (rel === "" && gated) {
      gated = false;
      return gate.promise;
    }
    return base?.(cwd, rel) as ReturnType<typeof editorApi.filesList>;
  });
  fireEvent.click(refreshButton());
  await waitFor(() => expect(listCalls("")).toBe(before.list + 1));
  fireEvent.click(refreshButton());
  fireEvent.click(refreshButton());
  await settle();
  expect(listCalls("")).toBe(before.list + 1);
  gate.resolve(listing([dir("src"), file("README.md")]));
  await waitFor(() => expect(listCalls("")).toBe(before.list + 2));
  await waitFor(() => expect(statusCalls()).toBe(before.status + 2));
  await settle();
  expect(listCalls("")).toBe(before.list + 2);
  expect(statusCalls()).toBe(before.status + 2);

  vi.advanceTimersByTime(6_000);
  before = counts();
  fireEvent.focus(window);
  vi.advanceTimersByTime(1_000);
  fireEvent.focus(window);
  await expectOneMore(before);
});
