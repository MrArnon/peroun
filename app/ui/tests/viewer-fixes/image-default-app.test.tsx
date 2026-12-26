import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import ImageView from "../../src/viewer/image/ImageView";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  type BlobUrls,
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
  vi.mocked(viewerApi.viewerBytes).mockReset().mockRejectedValue("fake read failure");
  vi.mocked(api.viewerOpenDefault).mockReset().mockRejectedValue("No app opens this file");
  urls = stubBlobUrls();
  restoreLayout = stubLayout();
  stubObservers();
});

afterEach(() => {
  cleanup();
  urls.restore();
  restoreLayout();
  vi.unstubAllGlobals();
});

test("a refused open in the default app from an unreadable image says why", async () => {
  render(<ImageView {...viewProps(fakeFile())} />);
  fireEvent.click(await screen.findByRole("button", { name: "Open in default app" }));
  expect(await screen.findByText("No app opens this file")).toBeInTheDocument();
});
