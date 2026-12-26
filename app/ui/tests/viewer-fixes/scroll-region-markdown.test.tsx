import { cleanup, render, screen } from "@testing-library/react";
import { Suspense } from "react";
import { afterEach, expect, test, vi } from "vitest";
import MarkdownView from "../../src/viewer/markdown/MarkdownView";
import { viewerText } from "../../src/viewer/viewerApi";
import { fakeFile, text, viewProps } from "../markdown-html-viewer/helpers";

vi.mock("../../src/viewer/viewerApi", async (orig) =>
  (await import("../markdown-html-viewer/mocks")).viewerApiMock(orig),
);
vi.mock("../../src/api", async (orig) =>
  (await import("../markdown-html-viewer/mocks")).apiMock(orig),
);

afterEach(cleanup);

test("rendered Markdown is a named region that takes focus", async () => {
  vi.mocked(viewerText).mockResolvedValue(text("# Fake heading\n\nFake body."));
  const file = fakeFile();
  render(
    <Suspense fallback={null}>
      <MarkdownView {...viewProps(file)} />
    </Suspense>,
  );
  await screen.findByRole("heading", { name: "Fake heading" });
  expect(screen.getByRole("region", { name: file.name }).tabIndex).toBe(0);
});
