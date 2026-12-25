// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { Suspense } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { VIEWS } from "../../src/viewer/kinds";
import { viewerText } from "../../src/viewer/viewerApi";
import { fakeFile, text, viewProps } from "./helpers";

vi.mock("../../src/viewer/viewerApi", async (orig) =>
  (await import("./mocks")).viewerApiMock(orig),
);
vi.mock("../../src/api", async (orig) => (await import("./mocks")).apiMock(orig));
vi.mock("../../src/viewer/tokens/CodeBlock", async () => (await import("./mocks")).codeBlockMock());
vi.mock("../../src/viewer/code/CodeView", async () => (await import("./mocks")).codeViewMock());

afterEach(cleanup);

const budget = (name: string) => {
  const url = import.meta.url.replace(
    /tests\/markdown-html-viewer\/lazy-views\.test\.tsx$/,
    `lazy-chunks.d/${name}.json`,
  );
  return JSON.parse(readFileSync(fileURLToPath(url), "utf8"));
};

test("views_are_lazy", async () => {
  const lazy = Symbol.for("react.lazy");
  expect((VIEWS.markdown as unknown as { $$typeof: symbol }).$$typeof).toBe(lazy);
  expect((VIEWS.html as unknown as { $$typeof: symbol }).$$typeof).toBe(lazy);

  vi.mocked(viewerText).mockResolvedValue(text("# Lazy fake"));
  const Markdown = VIEWS.markdown;
  render(
    <Suspense fallback={<p>Loading view</p>}>
      <Markdown {...viewProps(fakeFile())} />
    </Suspense>,
  );
  expect(screen.getByText("Loading view")).toBeInTheDocument();
  expect(await screen.findByRole("heading", { name: "Lazy fake" })).toBeInTheDocument();

  cleanup();
  vi.mocked(viewerText).mockResolvedValue(text("<p>fake</p>"));
  const Html = VIEWS.html;
  const page = fakeFile({ id: "h-2", kind: "html", name: "p.html", path: "/fake/root/p.html" });
  const { container } = render(
    <Suspense fallback={<p>Loading view</p>}>
      <Html {...viewProps(page)} />
    </Suspense>,
  );
  expect(screen.getByText("Loading view")).toBeInTheDocument();
  await waitFor(() => expect(container.querySelector("iframe")).not.toBeNull());

  expect(budget("MarkdownView")).toEqual({ kb: 4 });
  expect(budget("HtmlView")).toEqual({ kb: 2 });
});
