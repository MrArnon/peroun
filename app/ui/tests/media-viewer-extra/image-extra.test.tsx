import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import ImageView from "../../src/viewer/image/ImageView";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  type BlobUrls,
  fakeBytes,
  fakeFile,
  stubBlobUrls,
  stubLayout,
  stubObservers,
  viewProps,
} from "../media-viewer/helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");

let urls: BlobUrls;
let restoreLayout: () => void;

beforeEach(() => {
  vi.mocked(viewerApi.viewerBytes).mockReset().mockResolvedValue(fakeBytes());
  vi.mocked(api.viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  urls = stubBlobUrls();
  restoreLayout = stubLayout();
  stubObservers();
});

afterEach(() => {
  cleanup();
  urls.restore();
  restoreLayout();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test("a_failed_read_says_the_file_could_not_be_read", async () => {
  vi.mocked(viewerApi.viewerBytes).mockReset().mockRejectedValue(new Error("fake read failure"));
  render(<ImageView {...viewProps(fakeFile())} />);
  expect(await screen.findByText("The file could not be read")).toBeInTheDocument();
  expect(screen.queryByText("This image type cannot be shown here")).toBeNull();
  expect(screen.getByRole("button", { name: "Open in default app" })).toBeInTheDocument();
});

test("image_toolbar_has_one_tab_stop_and_arrow_keys", async () => {
  const file = fakeFile();
  render(<ImageView {...viewProps(file)} />);
  await screen.findByRole("img", { name: file.name });
  expect(screen.getByRole("region", { name: file.name }).tabIndex).toBe(0);
  const bar = screen.getByRole("toolbar", { name: "Image" });
  const buttons = [...bar.querySelectorAll("button")];
  expect(buttons.filter((b) => b.tabIndex === 0)).toEqual([buttons[0]]);
  act(() => buttons[0].focus());
  fireEvent.keyDown(buttons[0], { key: "ArrowRight" });
  expect(buttons[1]).toHaveFocus();
  expect(buttons.filter((b) => b.tabIndex === 0)).toEqual([buttons[1]]);
  fireEvent.keyDown(buttons[1], { key: "ArrowLeft" });
  fireEvent.keyDown(buttons[0], { key: "ArrowLeft" });
  expect(buttons[buttons.length - 1]).toHaveFocus();
});
