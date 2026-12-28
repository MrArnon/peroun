import { act, cleanup, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";

const loads = { count: 0 };
const FakeSystemPreview = () => <p>Fake SystemPreview</p>;

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");

const SYSTEMS = {
  windows: ["Win32", "Mozilla/5.0 (Windows NT 10.0; Win64; x64; Fake)"],
  mac: ["MacIntel", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7; Fake)"],
  linux: ["Linux x86_64", "Mozilla/5.0 (X11; Linux x86_64; Fake)"],
} as const;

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

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

async function mount(os: keyof typeof SYSTEMS) {
  const [platform, agent] = SYSTEMS[os];
  vi.spyOn(navigator, "platform", "get").mockReturnValue(platform);
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(agent);
  vi.resetModules();
  loads.count = 0;
  vi.doMock("../../src/viewer/system/SystemPreview", () => {
    loads.count += 1;
    return { SystemPreview: FakeSystemPreview, default: FakeSystemPreview };
  });
  const { SystemPreviewSlot } = (await import("../../src/viewer/system/SystemPreviewSlot")) as {
    SystemPreviewSlot: ComponentType<{ file: ViewerFile; reason: "other" | "undecodable" }>;
  };
  const view = render(<SystemPreviewSlot file={file} reason="other" />);
  await act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });
  return view;
}

test("system_preview_chunk_is_not_requested_off_windows", async () => {
  for (const os of ["mac", "linux"] as const) {
    const view = await mount(os);
    expect(loads.count, `${os} requests no preview chunk`).toBe(0);
    expect(view.container).toBeEmptyDOMElement();
    cleanup();
  }
});

test("system_preview_chunk_loads_on_windows", async () => {
  await mount("windows");
  expect(await screen.findByText("Fake SystemPreview")).toBeInTheDocument();
  expect(loads.count).toBe(1);
});
