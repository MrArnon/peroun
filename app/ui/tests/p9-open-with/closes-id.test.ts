import { screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { openWithChoices } from "../../src/ui/openWith";
import { CANCELLED, callOrder, OPENED, onPlatform } from "./helpers";

vi.mock("../../src/api");

const pick = () => vi.mocked(api.openWithPick);
const close = () => vi.mocked(api.viewerClose);
const ID = "v-fake-3";

const runPick = (id: () => Promise<string>, notice?: (text: string) => void) => {
  const [choice] = openWithChoices(id, notice);
  if (!choice) throw new Error("no Open with choice");
  void choice.run();
};

beforeEach(() => {
  onPlatform("mac");
  pick().mockReset();
  close().mockReset().mockResolvedValue(undefined);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  document.body.replaceChildren();
});

test.each([
  ["opened", () => pick().mockResolvedValue(OPENED)],
  ["cancelled", () => pick().mockResolvedValue(CANCELLED)],
  ["unsupported", () => pick().mockResolvedValue({ outcome: "unsupported" })],
  ["an error", () => pick().mockRejectedValue(new Error("Fake pick failure"))],
])("open_with_closes_its_viewer_id (%s)", async (_, answer) => {
  answer();
  const notice = vi.fn();
  runPick(() => Promise.resolve(ID), notice);
  await waitFor(() => expect(close()).toHaveBeenCalledTimes(1));
  expect(pick()).toHaveBeenCalledWith(ID);
  expect(close()).toHaveBeenCalledWith(ID);
  expect(callOrder(api.openWithPick)).toBeLessThan(callOrder(api.viewerClose));
});

test("open_with_closes_its_viewer_id (an id that rejects)", async () => {
  const notice = vi.fn();
  runPick(() => Promise.reject(new Error("Fake open failure")), notice);
  await waitFor(() => expect(notice).toHaveBeenCalledWith("Fake open failure"));
  expect(pick()).not.toHaveBeenCalled();
  expect(close()).not.toHaveBeenCalled();
});

test("an error gives the caller's notice; a cancel gives none", async () => {
  const notice = vi.fn();
  pick().mockResolvedValue(CANCELLED);
  runPick(() => Promise.resolve(ID), notice);
  await waitFor(() => expect(close()).toHaveBeenCalledTimes(1));
  expect(notice).not.toHaveBeenCalled();

  pick().mockRejectedValue(new Error("Fake pick failure"));
  runPick(() => Promise.resolve(ID), notice);
  await waitFor(() => expect(notice).toHaveBeenCalledWith("Fake pick failure"));
});

test("without a notice of its own, an error shows one for a while", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  pick().mockRejectedValue(new Error("Fake programs refusal"));
  runPick(() => Promise.resolve(ID));
  expect(await screen.findByRole("alert")).toHaveTextContent("Fake programs refusal");

  pick().mockRejectedValue(new Error("Fake second failure"));
  runPick(() => Promise.resolve(ID));
  await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("Fake second failure"));
  expect(screen.getAllByRole("alert")).toHaveLength(1);

  vi.advanceTimersByTime(10_000);
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});

test("without a notice of its own, a cancel shows nothing", async () => {
  pick().mockResolvedValue(CANCELLED);
  runPick(() => Promise.resolve(ID));
  await waitFor(() => expect(close()).toHaveBeenCalledTimes(1));
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});
