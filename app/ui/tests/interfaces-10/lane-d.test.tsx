import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  clearDirty,
  dir,
  file,
  findItem,
  menuItem,
  mount,
  openFolder,
  resetMocks,
  serve,
} from "../explorer/helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
});

test("file_actions_stub_offers_none_yet", async () => {
  serve({ "": [dir("src")], src: [file("a.ts")] });
  const { props } = mount();
  await openFolder("src");
  fireEvent.contextMenu(await findItem("a.ts"));
  await menuItem("Copy path");
  for (const name of [/^Rename/, /^Delete$/, /^Move to/, /^New file/, /^New folder/]) {
    expect(screen.queryByRole("menuitem", { name }), String(name)).toBeNull();
  }
  expect(props.onRetarget).not.toHaveBeenCalled();
});
