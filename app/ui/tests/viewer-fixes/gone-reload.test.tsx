import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { VIEWS } from "../../src/viewer/kinds";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import { fakeFile, installViews, settle, stampOf, tabProps } from "../viewer-shell/helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/kinds", () => ({ VIEWS: {} }));

beforeEach(() => {
  vi.useFakeTimers();
  installViews(VIEWS);
  vi.mocked(api.viewerOpen).mockReset().mockResolvedValue(fakeFile());
  vi.mocked(api.viewerClose).mockReset().mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("Reload on a dropped id opens the path again", async () => {
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValueOnce(null);
  render(<ViewerView {...tabProps()} />);
  await settle();
  expect(screen.getByText("The file was moved or deleted")).toBeInTheDocument();

  const fresh = fakeFile({ id: "v-fake-2" });
  vi.mocked(api.viewerOpen).mockResolvedValue(fresh);
  vi.mocked(viewerApi.viewerStat).mockResolvedValue(stampOf(fresh));
  const reload = screen
    .getAllByRole("button", { name: "Reload" })
    .find((b) => b.closest(".viewer-line"));
  fireEvent.click(reload as HTMLElement);
  await settle();
  expect(api.viewerOpen).toHaveBeenCalledTimes(2);
  await settle();
  expect(screen.getByTestId("kind-view")).toBeInTheDocument();
  expect(screen.queryByText("The file was moved or deleted")).toBeNull();
});

test("a failed reopen keeps the header and a Reload that tries again", async () => {
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValueOnce(null);
  render(<ViewerView {...tabProps()} />);
  await settle();
  vi.mocked(api.viewerOpen).mockRejectedValueOnce("The file was moved or deleted");
  const line = () =>
    screen.getAllByRole("button", { name: "Reload" }).find((b) => b.closest(".viewer-line"));
  fireEvent.click(line() as HTMLElement);
  await settle();
  expect(api.viewerOpen).toHaveBeenCalledTimes(2);
  expect(screen.getByRole("toolbar", { name: "beta.ts" })).toBeInTheDocument();

  const back = fakeFile({ id: "v-fake-3" });
  vi.mocked(api.viewerOpen).mockResolvedValue(back);
  vi.mocked(viewerApi.viewerStat).mockResolvedValue(stampOf(back));
  fireEvent.click(line() as HTMLElement);
  await settle();
  await settle();
  expect(api.viewerOpen).toHaveBeenCalledTimes(3);
  expect(screen.getByTestId("kind-view")).toBeInTheDocument();
});
