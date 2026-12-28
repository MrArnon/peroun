import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import SystemPreview from "../../src/viewer/system/SystemPreview";
import { viewerSystemPreview } from "../../src/viewer/viewerApi";
import { type BlobUrls, fakeBytes, stubBlobUrls } from "../media-viewer/helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");

const SHOW = "Show a preview from the system";

const file = {
  id: "v-fake-other",
  path: "/fake/repo/fake.bin",
  name: "fake.bin",
  kind: "other",
  bytes: 12,
  modifiedMs: 1_700_000_000_000,
  mediaType: null,
  language: null,
  tooLarge: false,
  repo: null,
  relative: null,
  quickLook: false,
} as unknown as ViewerFile;

let urls: BlobUrls;

beforeEach(() => {
  urls = stubBlobUrls();
});

afterEach(() => {
  cleanup();
  urls.restore();
  vi.mocked(viewerSystemPreview).mockReset();
});

test("the_preview_button_keeps_focus_while_busy_and_hands_it_to_the_image", async () => {
  let give: (bytes: ArrayBuffer) => void = () => {};
  vi.mocked(viewerSystemPreview).mockReturnValue(
    new Promise<ArrayBuffer>((resolve) => {
      give = resolve;
    }),
  );
  render(<SystemPreview file={file} reason="other" />);
  const button = screen.getByRole("button", { name: SHOW });
  button.focus();
  fireEvent.click(button);

  await waitFor(() => expect(button).toHaveAttribute("aria-disabled", "true"));
  expect(button).not.toBeDisabled();
  expect(document.activeElement).toBe(button);
  fireEvent.click(button);
  expect(viewerSystemPreview).toHaveBeenCalledTimes(1);

  await act(async () => give(fakeBytes(16)));
  const figure = await screen.findByRole("figure");
  await waitFor(() => expect(document.activeElement).toBe(figure));
});
