import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { notebookRead } from "../../src/viewer/viewerApi";
import { code, mount, notebook, textHost, tinted } from "./helpers";
import { codeBlock, resetList } from "./mocks";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  notebookRead: vi.fn(),
}));
vi.mock("../../src/viewer/tokens/CodeBlock", async () => ({
  CodeBlock: (await import("./mocks")).CodeBlockMock,
}));
vi.mock("../../src/viewer/tokens/languages", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/languages")>()),
  languageFor: vi.fn((hint: string | null) => hint),
}));
vi.mock("react-virtuoso", async () => ({ Virtuoso: (await import("./mocks")).FakeVirtuoso }));

beforeEach(() => {
  resetList();
  codeBlock.mockClear();
  vi.mocked(notebookRead).mockReset();
});
afterEach(cleanup);

test("text_and_stream_outputs", async () => {
  const { articles } = await mount(
    notebook([
      code([
        { kind: "text", stream: "stdout", text: "fake stdout line\n" },
        { kind: "text", stream: "stderr", text: "fake stderr line\n" },
        { kind: "text", stream: null, text: "fake result line" },
      ]),
    ]),
  );
  const cell = articles[0];
  const out = textHost(cell, "fake stdout line");
  const err = textHost(cell, "fake stderr line");
  const result = textHost(cell, "fake result line");
  expect(out?.closest("pre")).not.toBeNull();
  expect(err?.closest("pre")).not.toBeNull();
  expect(result?.closest("pre")).not.toBeNull();
  expect(tinted(err as HTMLElement, cell)).toBe(true);
  expect(tinted(out as HTMLElement, cell)).toBe(false);
  expect(tinted(result as HTMLElement, cell)).toBe(false);
  expect(within(cell).getByText("stderr")).toBeInTheDocument();
  expect(within(cell).getAllByText("stderr")).toHaveLength(1);
});

test("image_outputs", async () => {
  const { articles } = await mount(
    notebook([
      code([
        { kind: "image", mediaType: "image/png", dataBase64: "ZmFrZS1wbmc=" },
        { kind: "image", mediaType: "image/svg+xml", dataBase64: "PHN2Zz48L3N2Zz4=" },
      ]),
    ]),
  );
  const cell = articles[0];
  const images = within(cell).getAllByRole("img", { name: "Output image" });
  expect(images.map((img) => img.getAttribute("src"))).toEqual([
    "data:image/png;base64,ZmFrZS1wbmc=",
    "data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=",
  ]);
  expect(cell.querySelector("svg")).toBeNull();
});

test("html_outputs_are_sandboxed", async () => {
  const html = '<table><tr><td id="fake-html-cell">fake frame cell</td></tr></table>';
  const { articles } = await mount(notebook([code([{ kind: "html", html }])]));
  const frame = within(articles[0]).getByTitle("HTML output");
  expect(frame.tagName).toBe("IFRAME");
  expect(frame.getAttribute("sandbox")).toBe("");
  expect(frame.getAttribute("height") === "320" || frame.style.height === "320px").toBe(true);
  expect(frame.getAttribute("srcdoc")).toContain('id="fake-html-cell"');
  expect(frame.hasAttribute("src")).toBe(false);
  expect(document.getElementById("fake-html-cell")).toBeNull();
  expect(screen.queryByText("fake frame cell")).toBeNull();
});

test("error_outputs", async () => {
  const { articles } = await mount(
    notebook([
      code([
        {
          kind: "error",
          name: "FakeError",
          value: "fake value",
          traceback: ["fake trace line one", "fake trace line two"],
        },
      ]),
    ]),
  );
  const cell = articles[0];
  const heading = [...cell.querySelectorAll("*")].find((e) =>
    /^\s*FakeError\W*fake value\s*$/.test(e.textContent ?? ""),
  );
  expect(heading).toBeDefined();
  const one = textHost(cell, "fake trace line one");
  const two = textHost(cell, "fake trace line two");
  expect(one?.closest("pre")).not.toBeNull();
  expect(two?.closest("pre")).not.toBeNull();
  expect(tinted(one as HTMLElement, cell)).toBe(true);
  expect(tinted(heading as Element, cell)).toBe(true);
});

test("omitted_outputs_say_their_type", async () => {
  const { articles } = await mount(
    notebook([
      code([
        { kind: "omitted", mediaTypes: ["application/vnd.custom+json"] },
        { kind: "omitted", mediaTypes: ["application/x-fake-one", "application/x-fake-two"] },
      ]),
    ]),
  );
  const cell = articles[0];
  expect(
    within(cell).getByText("Output not shown: application/vnd.custom+json"),
  ).toBeInTheDocument();
  expect(
    within(cell).getByText("Output not shown: application/x-fake-one, application/x-fake-two"),
  ).toBeInTheDocument();
});

test("output_text_is_inert", async () => {
  const hostile = "<img src=x onerror=alert(1)>";
  const { articles } = await mount(
    notebook([code([{ kind: "text", stream: "stdout", text: hostile }])]),
  );
  const cell = articles[0];
  expect(textHost(cell, hostile)).not.toBeNull();
  expect(cell.querySelector("img")).toBeNull();
  expect(document.querySelector("img[onerror]")).toBeNull();
});
