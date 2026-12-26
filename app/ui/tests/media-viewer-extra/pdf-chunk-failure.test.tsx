import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import PdfView from "../../src/viewer/pdf/PdfView";
import * as viewerApi from "../../src/viewer/viewerApi";
import { fakeBytes, fakeFile, stubLayout, stubObservers, viewProps } from "../media-viewer/helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/pdf/library", () => {
  throw new Error("fake chunk load failure");
});

let restoreLayout: () => void;

beforeEach(() => {
  vi.mocked(viewerApi.viewerBytes).mockReset().mockResolvedValue(fakeBytes());
  restoreLayout = stubLayout();
  stubObservers();
});

afterEach(() => {
  cleanup();
  restoreLayout();
  vi.unstubAllGlobals();
});

test("a_library_that_fails_to_load_says_so", async () => {
  render(<PdfView {...viewProps(fakeFile({ name: "lambda-fake.pdf", kind: "pdf" }))} />);
  expect(await screen.findByText("This PDF could not be shown")).toBeInTheDocument();
});
