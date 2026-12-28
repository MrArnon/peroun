import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import * as api from "../../src/api";
import ImageView from "../../src/viewer/image/ImageView";
import { VIEWS } from "../../src/viewer/kinds";
import { type SessionLinks, SessionLinksContext } from "../../src/viewer/openFile";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  type BlobUrls,
  fakeBytes,
  fakeFile as fakeImage,
  stubBlobUrls,
  stubLayout,
  stubObservers,
  viewProps,
} from "../media-viewer/helpers";
import { fakeFile, installViews, lastProps, stampOf, tabProps } from "../viewer-shell/helpers";
import { seen } from "./fake-view";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/kinds", () => ({ VIEWS: {} }));
vi.mock("../../src/viewer/system/SystemPreviewSlot", async () =>
  (await import("./fake-view")).fakeView("SystemPreviewSlot"),
);

let urls: BlobUrls;
let restoreLayout: () => void;

beforeEach(() => {
  installViews(VIEWS);
  delete seen.props.SystemPreviewSlot;
  vi.mocked(api.viewerClose).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  vi.mocked(viewerApi.viewerBytes).mockReset().mockResolvedValue(fakeBytes());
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

const links: SessionLinks = {
  sendToSession: vi.fn(),
  reviewSessions: vi.fn(() => []),
};

async function showWith(file: ViewerFile, agentBusy: boolean | undefined, withLinks: boolean) {
  vi.mocked(api.viewerOpen).mockResolvedValue(file);
  vi.mocked(viewerApi.viewerStat).mockResolvedValue(stampOf(file));
  const view = <ViewerView {...tabProps({ path: file.path, agentBusy })} />;
  render(
    withLinks ? (
      <SessionLinksContext.Provider value={links}>{view}</SessionLinksContext.Provider>
    ) : (
      view
    ),
  );
  await act(async () => {});
}

test("code_view_gets_the_tab_agent_busy", async () => {
  for (const busy of [true, false]) {
    await showWith(fakeFile(), busy, true);
    expect(await screen.findByTestId("kind-view")).toBeInTheDocument();
    const props = lastProps();
    expect(props.agentBusy, `agentBusy ${busy}`).toBe(busy);
    expect(props.sendToSession).toBe(links.sendToSession);
    expect(props.reviewSessions).toBe(links.reviewSessions);
    cleanup();
  }
});

test("system_preview_slot_is_mounted", async () => {
  const other = fakeFile({
    id: "v-fake-other",
    path: "/r/data/fake.bin",
    name: "fake.bin",
    relative: "data/fake.bin",
    kind: "other",
    language: null,
  });
  await showWith(other, false, false);
  expect(await screen.findByText("Fake SystemPreviewSlot")).toBeInTheDocument();
  expect(seen.props.SystemPreviewSlot).toMatchObject({ file: other, reason: "other" });
  cleanup();

  delete seen.props.SystemPreviewSlot;
  const image = fakeImage({ id: "vf-fake-odd" });
  render(<ImageView {...viewProps(image)} />);
  const img = await waitFor(() => screen.getByRole("img", { name: /alpha\.png/ }));
  expect(screen.queryByText("Fake SystemPreviewSlot")).toBeNull();
  fireEvent.error(img);
  expect(await screen.findByText("Fake SystemPreviewSlot")).toBeInTheDocument();
  expect(seen.props.SystemPreviewSlot).toMatchObject({ file: image, reason: "undecodable" });
});
