import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import type { KindViewProps, ViewerTabProps } from "../../src/viewer/types";
import {
  type BlobUrls,
  fakeBytes,
  fakeFile as imageFile,
  stubBlobUrls,
  stubLayout,
  stubObservers,
  viewProps,
} from "../media-viewer/helpers";
import { fakeFile as shellFile, tabProps } from "../viewer-shell/helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");

const SHOW = "Show a preview from the system";
const DRAWN = "A still preview drawn by the system";
const NONE = "The system has no preview for this file";

type Os = "windows" | "mac" | "linux";
type SlotProps = { file: ViewerFile; reason: "other" | "undecodable" };

const SYSTEMS: Record<Os, [string, string]> = {
  windows: ["Win32", "Mozilla/5.0 (Windows NT 10.0; Win64; x64; Fake)"],
  mac: ["MacIntel", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7; Fake)"],
  linux: ["Linux x86_64", "Mozilla/5.0 (X11; Linux x86_64; Fake)"],
};

const otherFile = (over: Partial<ViewerFile> = {}): ViewerFile =>
  shellFile({
    id: "v-fake-other",
    kind: "other",
    name: "fake.bin",
    path: "/r/fake.bin",
    relative: "fake.bin",
    language: null,
    quickLook: false,
    ...over,
  });

let urls: BlobUrls;
let restoreLayout: () => void;

beforeEach(() => {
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

// The platform is set before the modules load, so a check made at import time sees it too.
async function load(os: Os) {
  const [platform, agent] = SYSTEMS[os];
  vi.spyOn(navigator, "platform", "get").mockReturnValue(platform);
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(agent);
  vi.resetModules();
  const api = await import("../../src/api");
  const viewerApi = await import("../../src/viewer/viewerApi");
  // Automocked modules keep their mock functions across resetModules; start each load clean.
  vi.mocked(viewerApi.viewerSystemPreview).mockClear();
  vi.mocked(api.viewerOpen).mockResolvedValue(otherFile());
  vi.mocked(api.viewerClose).mockResolvedValue(undefined);
  vi.mocked(api.viewerOpenDefault).mockResolvedValue(undefined);
  vi.mocked(viewerApi.viewerStat).mockResolvedValue({
    bytes: 12_300,
    modifiedMs: 1_700_000_000_000,
  });
  vi.mocked(viewerApi.viewerReveal).mockResolvedValue(undefined);
  vi.mocked(viewerApi.viewerQuickLook).mockResolvedValue(undefined);
  vi.mocked(viewerApi.viewerBytes).mockResolvedValue(fakeBytes());
  vi.mocked(viewerApi.viewerSystemPreview).mockResolvedValue(fakeBytes(16));
  const { SystemPreviewSlot } = (await import("../../src/viewer/system/SystemPreviewSlot")) as {
    SystemPreviewSlot: ComponentType<SlotProps>;
  };
  const ViewerView = (await import("../../src/viewer/ViewerView"))
    .default as ComponentType<ViewerTabProps>;
  const ImageView = (await import("../../src/viewer/image/ImageView"))
    .default as ComponentType<KindViewProps>;
  return { api, viewerApi, SystemPreviewSlot, ViewerView, ImageView };
}

const pause = (ms = 60) =>
  act(async () => {
    await new Promise((r) => setTimeout(r, ms));
  });

test("preview_button_on_windows_other_files", async () => {
  const win = await load("windows");
  render(<win.ViewerView {...tabProps({ path: "/r/fake.bin" })} />);
  expect(await screen.findByRole("button", { name: SHOW }, { timeout: 3000 })).toBeInTheDocument();
  expect(screen.getByText("This file is not shown here")).toBeInTheDocument();
  expect(win.viewerApi.viewerSystemPreview).not.toHaveBeenCalled();
  cleanup();

  for (const os of ["mac", "linux"] as const) {
    const other = await load(os);
    render(<other.ViewerView {...tabProps({ path: "/r/fake.bin" })} />);
    expect(await screen.findByText("This file is not shown here")).toBeInTheDocument();
    await pause();
    expect(screen.queryByRole("button", { name: SHOW })).not.toBeInTheDocument();
    cleanup();

    const slot = render(<other.SystemPreviewSlot file={otherFile()} reason="other" />);
    await pause();
    expect(slot.container).toBeEmptyDOMElement();
    expect(other.viewerApi.viewerSystemPreview).not.toHaveBeenCalled();
    cleanup();
  }
});

const busyShown = () => {
  const button = screen.queryByRole("button", { name: SHOW }) as HTMLButtonElement | null;
  return (
    button === null ||
    button.disabled ||
    button.getAttribute("aria-busy") === "true" ||
    document.querySelector('[aria-busy="true"]') !== null
  );
};

const blobImage = () =>
  waitFor(() => {
    const img = document.querySelector<HTMLImageElement>('img[src^="blob:"]');
    expect(img).not.toBeNull();
    return img as HTMLImageElement;
  });

test("preview_shows_as_an_image", async () => {
  const win = await load("windows");
  let answer: (bytes: ArrayBuffer) => void = () => {};
  vi.mocked(win.viewerApi.viewerSystemPreview).mockReturnValue(
    new Promise<ArrayBuffer>((resolve) => {
      answer = resolve;
    }),
  );
  const view = render(<win.SystemPreviewSlot file={otherFile()} reason="other" />);
  fireEvent.click(await screen.findByRole("button", { name: SHOW }, { timeout: 3000 }));
  expect(win.viewerApi.viewerSystemPreview).toHaveBeenCalledWith("v-fake-other");
  await waitFor(() => expect(busyShown()).toBe(true));
  const again = screen.queryByRole("button", { name: SHOW });
  if (again) fireEvent.click(again);
  expect(win.viewerApi.viewerSystemPreview).toHaveBeenCalledTimes(1);

  await act(async () => answer(fakeBytes(16)));
  const img = await blobImage();
  const shown = img.getAttribute("src") as string;
  expect(urls.blobs).toHaveLength(1);
  expect(urls.blobs[0].type).toBe("image/png");
  expect(await screen.findByText(DRAWN)).toBeInTheDocument();
  expect(urls.revoke).not.toHaveBeenCalledWith(shown);

  view.unmount();
  expect(urls.revoke).toHaveBeenCalledWith(shown);

  vi.mocked(win.viewerApi.viewerSystemPreview).mockResolvedValue(fakeBytes(16));
  const next = render(<win.SystemPreviewSlot file={otherFile()} reason="other" />);
  fireEvent.click(await screen.findByRole("button", { name: SHOW }, { timeout: 3000 }));
  const second = (await blobImage()).getAttribute("src") as string;
  next.rerender(
    <win.SystemPreviewSlot
      file={otherFile({ id: "v-fake-reloaded", modifiedMs: 1_700_000_009_000 })}
      reason="other"
    />,
  );
  await waitFor(() => expect(urls.revoke).toHaveBeenCalledWith(second));
  next.unmount();

  vi.mocked(win.viewerApi.viewerSystemPreview).mockRejectedValue(NONE);
  render(<win.SystemPreviewSlot file={otherFile()} reason="other" />);
  fireEvent.click(await screen.findByRole("button", { name: SHOW }, { timeout: 3000 }));
  expect(await screen.findByText(NONE)).toBeInTheDocument();
  expect(document.querySelector('img[src^="blob:"]')).toBeNull();
  expect(screen.queryByText(DRAWN)).not.toBeInTheDocument();
});

const brokenImage = async (ImageView: ComponentType<KindViewProps>) => {
  render(<ImageView {...viewProps(imageFile())} />);
  const img = await waitFor(() => screen.getByRole("img", { name: /alpha\.png/ }));
  fireEvent.error(img);
  expect(await screen.findByText("This image type cannot be shown here")).toBeInTheDocument();
};

test("undecodable_images_offer_the_preview", async () => {
  const win = await load("windows");
  await brokenImage(win.ImageView);
  fireEvent.click(await screen.findByRole("button", { name: SHOW }, { timeout: 3000 }));
  expect(win.viewerApi.viewerSystemPreview).toHaveBeenCalledWith("vf-fake-1");
  await blobImage();
  expect(await screen.findByText(DRAWN)).toBeInTheDocument();
  cleanup();

  for (const os of ["mac", "linux"] as const) {
    const other = await load(os);
    await brokenImage(other.ImageView);
    await pause();
    expect(screen.queryByRole("button", { name: SHOW })).not.toBeInTheDocument();
    expect(other.viewerApi.viewerSystemPreview).not.toHaveBeenCalled();
    cleanup();
  }
});

test("linux_quick_preview_in_the_header", async () => {
  const linux = await load("linux");
  const file = otherFile({ quickLook: true });
  vi.mocked(linux.api.viewerOpen).mockResolvedValue(file);
  render(<linux.ViewerView {...tabProps({ path: file.path })} />);
  const bar = await screen.findByRole("toolbar", { name: "fake.bin" });
  const quick = await within(bar).findByRole("button", { name: "Quick preview" });
  fireEvent.click(quick);
  await waitFor(() => expect(linux.viewerApi.viewerQuickLook).toHaveBeenCalledWith("v-fake-other"));
  expect(linux.viewerApi.viewerQuickLook).toHaveBeenCalledTimes(1);

  const reload = within(bar).getByRole("button", { name: "Reload" });
  reload.focus();
  fireEvent.keyDown(reload, { key: "y", code: "KeyY", ctrlKey: true });
  await pause();
  expect(linux.viewerApi.viewerQuickLook).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("button", { name: SHOW })).not.toBeInTheDocument();
});

test("no_previewer_no_button", async () => {
  const linux = await load("linux");
  vi.mocked(linux.api.viewerOpen).mockResolvedValue(otherFile({ quickLook: false }));
  render(<linux.ViewerView {...tabProps({ path: "/r/fake.bin" })} />);
  const bar = await screen.findByRole("toolbar", { name: "fake.bin" });
  expect(within(bar).getByRole("button", { name: "Show in folder" })).toBeInTheDocument();
  expect(within(bar).queryByRole("button", { name: "Quick preview" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: SHOW })).not.toBeInTheDocument();
});
