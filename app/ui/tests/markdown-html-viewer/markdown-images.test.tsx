import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { viewerClose } from "../../src/api";
import { MarkdownBody } from "../../src/viewer/markdown/MarkdownBody";
import { viewerBytes, viewerOpenRelative } from "../../src/viewer/viewerApi";
import { fakeFile } from "./helpers";

vi.mock("../../src/viewer/viewerApi", async (orig) =>
  (await import("./mocks")).viewerApiMock(orig),
);
vi.mock("../../src/api", async (orig) => (await import("./mocks")).apiMock(orig));
vi.mock("../../src/viewer/tokens/CodeBlock", async () => (await import("./mocks")).codeBlockMock());
vi.mock("../../src/viewer/tokens/languages", async (orig) =>
  (await import("./mocks")).languagesMock(orig),
);

const base = fakeFile();
const created = vi.fn((_blob: Blob) => "blob:fake-1");
const revoked = vi.fn();
const realCreate = URL.createObjectURL;
const realRevoke = URL.revokeObjectURL;

beforeEach(() => {
  vi.clearAllMocks();
  URL.createObjectURL = created;
  URL.revokeObjectURL = revoked;
});
afterEach(() => {
  cleanup();
  URL.createObjectURL = realCreate;
  URL.revokeObjectURL = realRevoke;
});

test("relative_images_load_through_the_core", async () => {
  const probe = fakeFile({ id: "p-img", path: "/fake/root/img/a.png", name: "a.png" });
  vi.mocked(viewerOpenRelative).mockResolvedValueOnce({ ...probe, kind: "image" });
  vi.mocked(viewerBytes).mockResolvedValueOnce(new Uint8Array([1, 2, 3, 4]).buffer);
  const view = render(<MarkdownBody text="![a](img/a.png)" base={base} openFile={vi.fn()} />);

  const img = await screen.findByRole("img", { name: "a" });
  expect(img).toHaveAttribute("src", "blob:fake-1");
  expect(viewerOpenRelative).toHaveBeenCalledWith("f-1", "img/a.png");
  expect(viewerBytes).toHaveBeenCalledWith("p-img");
  await waitFor(() => expect(viewerClose).toHaveBeenCalledWith("p-img"));
  expect(revoked).not.toHaveBeenCalled();

  view.unmount();
  expect(revoked).toHaveBeenCalledWith("blob:fake-1");

  vi.clearAllMocks();
  const other = fakeFile({ id: "p-code", path: "/fake/root/img/c.png", kind: "code" });
  vi.mocked(viewerOpenRelative).mockResolvedValueOnce(other);
  const again = render(
    <MarkdownBody text="![alpha pic](img/c.png)" base={base} openFile={vi.fn()} />,
  );
  await waitFor(() => expect(viewerClose).toHaveBeenCalledWith("p-code"));
  expect(viewerOpenRelative).toHaveBeenCalledWith("f-1", "img/c.png");
  expect(again.container.textContent).toContain("alpha pic");
  expect(again.container.querySelector("img")).toBeNull();
  expect(viewerBytes).not.toHaveBeenCalled();
  expect(created).not.toHaveBeenCalled();
});

test("attachments_resolve_to_data_urls", () => {
  const md = "![a](attachment:alpha.png)\n\n![beta pic](attachment:beta.png)";
  const { container } = render(
    <MarkdownBody
      text={md}
      base={base}
      openFile={vi.fn()}
      attachments={{ "alpha.png": "data:image/png;base64,AAAA" }}
    />,
  );
  expect(screen.getByRole("img", { name: "a" })).toHaveAttribute(
    "src",
    "data:image/png;base64,AAAA",
  );
  expect(container.querySelectorAll("img")).toHaveLength(1);
  expect(container.textContent).toContain("beta pic");
  expect(viewerOpenRelative).not.toHaveBeenCalled();
});

test("remote_images_are_not_loaded", () => {
  const md = "![logo](https://x.test/l.png)";
  const { container } = render(<MarkdownBody text={md} base={base} openFile={vi.fn()} />);
  expect(container.textContent).toContain("logo");
  expect(container.textContent).toContain("Remote image not loaded");
  expect(container.querySelector("img")).toBeNull();
  expect(viewerOpenRelative).not.toHaveBeenCalled();
});
