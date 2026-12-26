import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  clearDirty,
  dir,
  file,
  findItem,
  item,
  menuItem,
  mount,
  openFolder,
  press,
  ROOT,
  resetMocks,
  select,
  serve,
} from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

const writeText = vi.fn();

beforeEach(() => {
  resetMocks();
  writeText.mockReset().mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
  serve({ "": [dir("src"), file("README.md")], src: [file("a.ts")] });
  vi.mocked(api.viewerOpen).mockImplementation((path: string) =>
    Promise.resolve({
      id: "v-fake-7",
      path,
      name: path.slice(path.lastIndexOf("/") + 1),
      kind: "code",
      bytes: 12,
      modifiedMs: 1000,
      mediaType: null,
      language: "ts",
      tooLarge: false,
      repo: null,
      relative: null,
      quickLook: false,
    }),
  );
});

afterEach(() => {
  cleanup();
  clearDirty();
});

const order = (fn: unknown) => vi.mocked(fn as () => void).mock.invocationCallOrder[0];

test("enter_opens_for_editing", async () => {
  const { props } = mount();
  await select("README.md");
  expect(props.openFile).not.toHaveBeenCalled();
  press("Enter");
  expect(props.openFile).toHaveBeenCalledTimes(1);
  expect(props.openFile).toHaveBeenCalledWith(`${ROOT}/README.md`, { edit: true });

  fireEvent.doubleClick(item("README.md"));
  expect(props.openFile).toHaveBeenCalledTimes(2);
  expect(props.openFile).toHaveBeenLastCalledWith(`${ROOT}/README.md`, { edit: true });

  fireEvent.contextMenu(item("README.md"));
  fireEvent.click(await menuItem("Open to the side"));
  expect(props.openFile).toHaveBeenLastCalledWith(`${ROOT}/README.md`, { edit: true, side: true });

  fireEvent.contextMenu(item("README.md"));
  fireEvent.click(await menuItem("Open"));
  expect(props.openFile).toHaveBeenLastCalledWith(`${ROOT}/README.md`, { edit: true });
  expect(props.openFile).toHaveBeenCalledTimes(4);
});

test("context_menu_actions", async () => {
  const { props } = mount();
  await openFolder("src");
  await select("a.ts");

  press("F10", { shiftKey: true });
  fireEvent.click(await menuItem("Copy path"));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith(`${ROOT}/src/a.ts`));
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());

  press("ContextMenu");
  fireEvent.click(await menuItem("Copy relative path"));
  await waitFor(() => expect(writeText).toHaveBeenLastCalledWith("src/a.ts"));

  fireEvent.contextMenu(await findItem("a.ts"));
  fireEvent.click(await menuItem("Show in folder"));
  await waitFor(() => expect(api.viewerClose).toHaveBeenCalledWith("v-fake-7"));
  expect(api.viewerOpen).toHaveBeenCalledWith(`${ROOT}/src/a.ts`);
  expect(viewerApi.viewerReveal).toHaveBeenCalledWith("v-fake-7");
  expect(order(api.viewerOpen)).toBeLessThan(order(viewerApi.viewerReveal));
  expect(order(viewerApi.viewerReveal)).toBeLessThan(order(api.viewerClose));
  expect(api.viewerOpenDefault).not.toHaveBeenCalled();

  vi.mocked(api.viewerOpen).mockClear();
  vi.mocked(api.viewerClose).mockClear();
  fireEvent.contextMenu(item("a.ts"));
  fireEvent.click(await menuItem("Open in default app"));
  await waitFor(() => expect(api.viewerClose).toHaveBeenCalledWith("v-fake-7"));
  expect(api.viewerOpenDefault).toHaveBeenCalledWith("v-fake-7");
  expect(order(api.viewerOpen)).toBeLessThan(order(api.viewerOpenDefault));
  expect(order(api.viewerOpenDefault)).toBeLessThan(order(api.viewerClose));
  expect(viewerApi.viewerReveal).toHaveBeenCalledTimes(1);
  expect(props.openFile).not.toHaveBeenCalled();
});
