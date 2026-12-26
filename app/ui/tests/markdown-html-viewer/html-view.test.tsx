import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Suspense } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SandboxFrame } from "../../src/viewer/frame/SandboxFrame";
import { withCsp } from "../../src/viewer/frame/srcdoc";
import HtmlView from "../../src/viewer/html/HtmlView";
import { viewerText } from "../../src/viewer/viewerApi";
import { fakeFile, sourceToggle, text, viewProps } from "./helpers";
import { codeViewSpy } from "./mocks";

vi.mock("../../src/viewer/viewerApi", async (orig) =>
  (await import("./mocks")).viewerApiMock(orig),
);
vi.mock("../../src/api", async (orig) => (await import("./mocks")).apiMock(orig));
vi.mock("../../src/viewer/tokens/CodeBlock", async () => (await import("./mocks")).codeBlockMock());
vi.mock("../../src/viewer/code/CodeView", async () => (await import("./mocks")).codeViewMock());

const file = fakeFile({
  id: "h-1",
  path: "/fake/root/page.html",
  name: "page.html",
  kind: "html",
  language: "html",
  relative: "page.html",
});
const page = "<!doctype html><html><head><title>t</title></head><body><p>fake</p></body></html>";

function expectSandboxed(frame: HTMLIFrameElement, html: string) {
  expect(frame.getAttribute("sandbox")).toBe("");
  expect(frame.getAttribute("referrerpolicy")).toBe("no-referrer");
  expect(frame.getAttribute("title")?.length).toBeGreaterThan(0);
  expect(frame.hasAttribute("srcdoc")).toBe(true);
  expect(frame.getAttribute("srcdoc")).toBe(withCsp(html));
  expect(frame.hasAttribute("src")).toBe(false);
  expect(frame.hasAttribute("allow")).toBe(false);
}

beforeEach(() => vi.clearAllMocks());
afterEach(cleanup);

test("html_frame_is_sandboxed", async () => {
  vi.mocked(viewerText).mockResolvedValue(text(page));
  const { container } = render(
    <Suspense fallback={null}>
      <HtmlView {...viewProps(file)} />
    </Suspense>,
  );
  await waitFor(() => expect(container.querySelector("iframe")).not.toBeNull());
  expect(viewerText).toHaveBeenCalledWith("h-1");
  const frames = container.querySelectorAll("iframe");
  expect(frames).toHaveLength(1);
  expectSandboxed(frames[0], page);

  cleanup();
  const direct = render(<SandboxFrame html="<p>fake output</p>" title="Fake output" />);
  const frame = direct.container.querySelector("iframe");
  if (!frame) throw new Error("no frame");
  expect(frame).toHaveAttribute("title", "Fake output");
  expectSandboxed(frame, "<p>fake output</p>");
});

test("html_source_toggle", async () => {
  vi.mocked(viewerText).mockResolvedValue(text(page));
  const { container } = render(
    <Suspense fallback={null}>
      <HtmlView {...viewProps(file)} />
    </Suspense>,
  );
  await waitFor(() => expect(container.querySelector("iframe")).not.toBeNull());
  fireEvent.click(sourceToggle());

  expect(await screen.findByTestId("code-view")).toHaveTextContent("code view h-1");
  expect(codeViewSpy.mock.calls.at(-1)?.[0].file).toBe(file);
  expect(container.querySelector("iframe")).toBeNull();
});
