import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { MarkdownBody } from "../../src/viewer/markdown/MarkdownBody";
import { fakeFile } from "../markdown-html-viewer/helpers";

vi.mock("../../src/viewer/viewerApi", async (orig) =>
  (await import("../markdown-html-viewer/mocks")).viewerApiMock(orig),
);
vi.mock("../../src/api", async (orig) =>
  (await import("../markdown-html-viewer/mocks")).apiMock(orig),
);
vi.mock("../../src/viewer/tokens/CodeBlock", async () =>
  (await import("../markdown-html-viewer/mocks")).codeBlockMock(),
);

afterEach(cleanup);

test("footnote_links_keep_their_accessible_names", () => {
  render(<MarkdownBody text={"Claim.[^1]\n\n[^1]: Note."} base={fakeFile()} openFile={vi.fn()} />);
  const back = screen.getByRole("button", { name: "Back to reference 1" });
  expect(back).toHaveTextContent("↩");
  const ref = screen.getByRole("button", { name: "1" });
  expect(ref).toHaveAttribute("aria-describedby", "footnote-label");
});

test("attachments_must_be_data_images", () => {
  const { container } = render(
    <MarkdownBody
      text={"![remote](attachment:a.png) ![svg](attachment:b.png)"}
      base={fakeFile()}
      openFile={vi.fn()}
      attachments={{ "a.png": "https://x.test/a.png", "b.png": "data:image/svg+xml;base64,AA" }}
    />,
  );
  expect(container.querySelectorAll("img")).toHaveLength(1);
  expect(screen.getByRole("img", { name: "svg" })).toHaveAttribute(
    "src",
    "data:image/svg+xml;base64,AA",
  );
  expect(container.textContent).toContain("remote");
});
