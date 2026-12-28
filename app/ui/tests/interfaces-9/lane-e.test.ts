import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

import { canOpenWith, openWithChoices } from "../../src/ui/openWith";
import { startOutsideOpen } from "../../src/workspace/outside";

beforeEach(() => {
  resetApi();
  mocks.outsideFilesTake = vi.fn().mockResolvedValue({ paths: [], foldersSkipped: 0 });
  mocks.viewerOpenOutside = vi.fn().mockRejectedValue("Not available yet");
  mocks.openWithPick = vi.fn().mockResolvedValue({ outcome: "unsupported" });
  mocks.onOutsideFiles = vi.fn(() => () => {});
});

afterEach(() => vi.clearAllMocks());

test("open_with_stub_offers_nothing", () => {
  const id = vi.fn(() => Promise.resolve("fake-viewer-id"));
  expect(openWithChoices(id)).toEqual([]);
  expect(canOpenWith()).toBe(false);
  expect(id).not.toHaveBeenCalled();
  expect(mocks.openWithPick).not.toHaveBeenCalled();
});

test("outside_stub_does_nothing", async () => {
  const show = vi.fn();
  const notice = vi.fn();
  const stop = startOutsideOpen({ show, notice });
  expect(typeof stop).toBe("function");
  await new Promise((r) => setTimeout(r, 20));
  stop();
  expect(show).not.toHaveBeenCalled();
  expect(notice).not.toHaveBeenCalled();
  expect(mocks.outsideFilesTake).not.toHaveBeenCalled();
  expect(mocks.onOutsideFiles).not.toHaveBeenCalled();
});
