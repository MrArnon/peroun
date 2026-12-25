import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { viewerOpenDefault } from "../../src/api";
import DocxView from "../../src/viewer/office/DocxView";
import { DOCX_OPTIONS, renderDocx } from "../../src/viewer/office/docxLibrary";
import { viewerBytes } from "../../src/viewer/viewerApi";
import { allElements, docxFile, fakeRender, shadowHost, viewProps } from "./helpers";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  viewerBytes: vi.fn(),
  slidesRead: vi.fn(),
}));
vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  viewerOpenDefault: vi.fn(),
}));
vi.mock("../../src/viewer/office/docxLibrary", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/office/docxLibrary")>()),
  renderDocx: vi.fn(),
}));

const bytes = new ArrayBuffer(16);

// The view's width reaches a fit-width computation through whichever measure it reads.
class FakeResizeObserver {
  constructor(private callback: ResizeObserverCallback) {}
  observe(target: Element) {
    const width = target.matches("section.docx") ? 800 : 400;
    const box = [{ inlineSize: width, blockSize: 500 }];
    queueMicrotask(() =>
      this.callback(
        [
          {
            target,
            contentRect: { width, height: 500 },
            contentBoxSize: box,
            borderBoxSize: box,
          } as unknown as ResizeObserverEntry,
        ],
        this as unknown as ResizeObserver,
      ),
    );
  }
  unobserve() {}
  disconnect() {}
}

beforeEach(() => {
  vi.mocked(viewerBytes).mockReset().mockResolvedValue(bytes);
  vi.mocked(renderDocx).mockReset().mockImplementation(fakeRender);
  vi.mocked(viewerOpenDefault).mockReset().mockResolvedValue(undefined);
  if (typeof globalThis.ResizeObserver === "undefined") {
    vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  }
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const mount = () => render(<DocxView {...viewProps(docxFile)} />);

test("docx_renders_into_a_shadow_root", async () => {
  const { container } = mount();
  await waitFor(() => expect(renderDocx).toHaveBeenCalledTimes(1));
  expect(viewerBytes).toHaveBeenCalledWith("fake-docx-1");
  const [given, body, styles] = vi.mocked(renderDocx).mock.calls[0];
  expect(given).toBe(bytes);
  expect(body).not.toBe(styles);
  const root = body.getRootNode();
  expect(root).toBeInstanceOf(ShadowRoot);
  expect(styles.getRootNode()).toBe(root);
  const host = (root as ShadowRoot).host;
  expect(container.contains(host)).toBe(true);
  expect(host.shadowRoot).toBe(root);
});

test("docx_options_are_safe", () => {
  expect(DOCX_OPTIONS.renderAltChunks).toBe(false);
  expect(DOCX_OPTIONS.renderChanges).toBe(false);
  expect(DOCX_OPTIONS.ignoreFonts).toBe(true);
  expect(DOCX_OPTIONS.useBase64URL).toBe(true);
  expect(DOCX_OPTIONS.experimental).toBe(false);
  expect(DOCX_OPTIONS.renderComments).toBe(false);
});

test("document_styles_stay_in_the_shadow_root", async () => {
  const before = getComputedStyle(document.body).color;
  let added: HTMLStyleElement | null = null;
  vi.mocked(renderDocx).mockImplementation(
    async (b: ArrayBuffer, body: HTMLElement, styles: HTMLElement) => {
      added = document.createElement("style");
      added.textContent = "body { color: red }";
      styles.appendChild(added);
      await fakeRender(b, body, styles);
    },
  );
  const { container } = mount();
  await waitFor(() => expect(added).not.toBeNull());
  await waitFor(() =>
    expect(shadowHost(container)?.shadowRoot?.textContent).toContain("Fake page text"),
  );
  const style = added as unknown as HTMLStyleElement;
  expect(style.isConnected).toBe(true);
  const root = style.getRootNode();
  expect(root).toBeInstanceOf(ShadowRoot);
  expect(shadowHost(container)?.shadowRoot).toBe(root);
  expect(getComputedStyle(document.body).color).toBe(before);
});

test("links_are_inert_with_their_address", async () => {
  const { container } = mount();
  const anchor = await waitFor(() => {
    const a = allElements(container).find((el) => el.tagName === "A");
    expect(a).toBeDefined();
    expect(a?.hasAttribute("href")).toBe(false);
    return a as HTMLElement;
  });
  expect(anchor.getAttribute("title")).toBe("https://x.test");
  expect(anchor).toHaveAttribute("aria-disabled", "true");

  const reached = vi.fn();
  window.addEventListener("click", reached);
  try {
    const click = new MouseEvent("click", { bubbles: true, cancelable: true, composed: true });
    anchor.dispatchEvent(click);
    expect(click.defaultPrevented).toBe(true);
    expect(reached).not.toHaveBeenCalled();
  } finally {
    window.removeEventListener("click", reached);
  }
});

test("docx_failure_says_so", async () => {
  vi.mocked(renderDocx).mockRejectedValue(new Error("fake broken document"));
  mount();
  expect(await screen.findByText("This document could not be shown")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Open in default app" }));
  await waitFor(() => expect(viewerOpenDefault).toHaveBeenCalledWith("fake-docx-1"));
});

// Pages are 800 px wide in a 400 px view, whichever measure the view reads.
function stubLayout(): () => void {
  const isPage = (el: Element) => el.matches("section.docx");
  const holdsPage = (el: Element) =>
    isPage(el) ||
    allElements(el as HTMLElement).some(isPage) ||
    (el.shadowRoot ? [...el.shadowRoot.querySelectorAll("section.docx")].length > 0 : false);
  const width = (el: Element) => (isPage(el) ? 800 : 400);
  const getters: Record<string, (el: Element) => unknown> = {
    clientWidth: width,
    offsetWidth: width,
    scrollWidth: (el) => (holdsPage(el) ? 800 : 400),
  };
  const proto = HTMLElement.prototype as unknown as Record<string, unknown>;
  const restores: (() => void)[] = [];
  for (const [key, get] of Object.entries(getters)) {
    const own = Object.getOwnPropertyDescriptor(proto, key);
    Object.defineProperty(proto, key, {
      configurable: true,
      get(this: Element) {
        return get(this);
      },
    });
    restores.push(() => {
      if (own) Object.defineProperty(proto, key, own);
      else delete proto[key];
    });
  }
  const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (
    this: Element,
  ) {
    const w = width(this);
    return { x: 0, y: 0, top: 0, left: 0, right: w, bottom: 500, width: w, height: 500 } as DOMRect;
  });
  restores.push(() => rect.mockRestore());
  return () => {
    for (const r of restores) r();
  };
}

function scaleIn(container: HTMLElement): number {
  const pattern =
    /(?:scale\(\s*|(?:^|[;\s])(?:scale|zoom|--[\w-]*(?:scale|zoom)[\w-]*)\s*:\s*)(-?[\d.]+)(%?)/i;
  for (const el of [container, ...allElements(container)]) {
    const m = (el.getAttribute("style") ?? "").match(pattern);
    if (m) return Number(m[1]) / (m[2] ? 100 : 1);
  }
  return 1;
}

const zoomControl = (name: string) =>
  screen.queryByRole("button", { name }) ?? screen.getByRole("radio", { name });

test("docx_zoom", async () => {
  const restore = stubLayout();
  try {
    const { container } = mount();
    await waitFor(() => expect(renderDocx).toHaveBeenCalled());
    await waitFor(() => {
      expect(scaleIn(container)).toBeGreaterThan(0);
      expect(scaleIn(container)).toBeLessThan(1);
    });
    fireEvent.click(zoomControl("100%"));
    await waitFor(() => expect(scaleIn(container)).toBe(1));
    fireEvent.click(zoomControl("Fit width"));
    await waitFor(() => expect(scaleIn(container)).toBeLessThan(1));
  } finally {
    restore();
  }
});
