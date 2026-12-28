import { cleanup, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { clearDirty, file, findItem, menuItem, mount, ROOT, resetMocks, serve } from "./helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

const asked = vi.hoisted(() => ({ id: null as null | (() => Promise<string>) }));
vi.mock("../../src/ui/openWith", () => ({
  canOpenWith: () => true,
  openWithChoices: (id: () => Promise<string>) => {
    asked.id = id;
    return [{ key: "fake-open-with", label: "Fake open with", run: () => {} }];
  },
}));

const viewerFile = (path: string) => ({
  id: "v-fake-9",
  path,
  name: path.slice(path.lastIndexOf("/") + 1),
  kind: "code" as const,
  bytes: 12,
  modifiedMs: 1000,
  mediaType: null,
  language: "ts",
  tooLarge: false,
  repo: null,
  relative: null,
  quickLook: false,
});

beforeEach(() => {
  resetMocks();
  asked.id = null;
  serve({ "": [file("README.md")] });
});

afterEach(() => {
  cleanup();
  clearDirty();
});

const choicesShown = async () => {
  mount();
  fireEvent.contextMenu(await findItem("README.md"));
  await menuItem("Fake open with");
  expect(asked.id).not.toBeNull();
  return asked.id as () => Promise<string>;
};

test("open_with_id_stays_open_for_the_pick", async () => {
  vi.mocked(api.viewerOpen).mockImplementation((path: string) => Promise.resolve(viewerFile(path)));
  const id = await choicesShown();
  expect(api.viewerOpen).not.toHaveBeenCalled();
  await expect(id()).resolves.toBe("v-fake-9");
  expect(api.viewerOpen).toHaveBeenCalledWith(`${ROOT}/README.md`);
  await new Promise((r) => setTimeout(r, 20));
  expect(api.viewerClose).not.toHaveBeenCalled();
});

test("open_with_id_rejects_when_the_open_fails", async () => {
  vi.mocked(api.viewerOpen).mockRejectedValue("fake open failure");
  const id = await choicesShown();
  await expect(id()).rejects.toBe("fake open failure");
  expect(api.viewerClose).not.toHaveBeenCalled();
});
