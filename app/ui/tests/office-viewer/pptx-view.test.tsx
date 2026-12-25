import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { SlideDeck } from "../../src/api";
import PptxView from "../../src/viewer/office/PptxView";
import { slidesRead } from "../../src/viewer/viewerApi";
import { deck, notesShown, notesToggle, pptxFile, slide, viewProps } from "./helpers";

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

beforeEach(() => vi.mocked(slidesRead).mockReset());
afterEach(cleanup);

async function show(d: SlideDeck) {
  vi.mocked(slidesRead).mockResolvedValue(d);
  const view = render(<PptxView {...viewProps(pptxFile)} />);
  await screen.findAllByRole("article");
  expect(slidesRead).toHaveBeenCalledWith("fake-pptx-1");
  return view;
}

const card = (n: number) => screen.getByRole("article", { name: `Slide ${n}` });

test("slides_show_in_order_with_numbers", async () => {
  await show(
    deck([
      slide(1, { title: "Fake opening" }),
      slide(2, { title: "Fake middle" }),
      slide(3, { title: null }),
    ]),
  );
  const articles = screen.getAllByRole("article");
  expect(articles).toHaveLength(3);
  articles.forEach((article, i) => {
    expect(article).toBe(card(i + 1));
  });
  expect(within(card(1)).getByRole("heading", { name: "Fake opening" })).toBeInTheDocument();
  expect(within(card(2)).getByRole("heading", { name: "Fake middle" })).toBeInTheDocument();
  expect(within(card(3)).getByRole("heading", { name: "Untitled slide" })).toBeInTheDocument();
});

test("levels_and_bullets", async () => {
  const p = (level: number, text: string, bullet = true) => ({ level, bullet, text });
  await show(
    deck([
      slide(1, {
        blocks: [
          {
            kind: "text",
            paragraphs: [
              p(0, "Alpha point"),
              p(1, "Beta detail"),
              p(1, "Gamma detail"),
              p(0, "Delta point"),
            ],
          },
          { kind: "text", paragraphs: [p(0, "Plain fake line", false)] },
        ],
      }),
    ]),
  );
  const item = (text: string) => {
    const li = within(card(1)).getByText(text).closest("li");
    expect(li, text).not.toBeNull();
    return li as HTMLLIElement;
  };
  const alpha = item("Alpha point");
  const delta = item("Delta point");
  expect(["UL", "OL"]).toContain(alpha.parentElement?.tagName);
  expect(delta.parentElement).toBe(alpha.parentElement);
  for (const nested of ["Beta detail", "Gamma detail"]) {
    const li = item(nested);
    expect(["UL", "OL"]).toContain(li.parentElement?.tagName);
    expect(li.parentElement?.closest("li")).toBe(alpha);
  }
  expect(item("Beta detail").parentElement).toBe(item("Gamma detail").parentElement);
  expect(alpha.parentElement?.closest("li")).toBeNull();
  expect(within(card(1)).getByText("Plain fake line").closest("li")).toBeNull();
});

test("tables_and_pictures", async () => {
  await show(
    deck([
      slide(1, {
        blocks: [
          {
            kind: "table",
            rows: [
              ["fake a1", "fake b1", "fake c1"],
              ["fake a2", "fake b2", "fake c2"],
            ],
          },
          { kind: "picture", name: "alpha chart" },
          { kind: "picture", name: null },
        ],
      }),
    ]),
  );
  const table = within(card(1)).getByRole("table");
  const cells = [
    ...within(table).queryAllByRole("cell"),
    ...within(table).queryAllByRole("columnheader"),
    ...within(table).queryAllByRole("rowheader"),
  ];
  expect(cells).toHaveLength(6);
  for (const text of ["fake a1", "fake b1", "fake c1", "fake a2", "fake b2", "fake c2"]) {
    expect(within(table).getByText(text)).toBeInTheDocument();
  }
  expect(within(card(1)).getByText("Picture: alpha chart")).toBeInTheDocument();
  expect(within(card(1)).getByText("Picture")).toBeInTheDocument();
});

test("notes_fold", async () => {
  await show(deck([slide(1, { notes: "Fake speaker notes" })]));
  const toggle = notesToggle(card(1));
  if (toggle.tagName !== "SUMMARY") expect(toggle).toHaveAttribute("aria-expanded", "false");
  expect(notesShown(card(1), "Fake speaker notes")).toBe(false);
  fireEvent.click(toggle);
  expect(notesShown(card(1), "Fake speaker notes")).toBe(true);
});

test("hidden_slides_are_marked", async () => {
  await show(deck([slide(1), slide(2, { hidden: true })]));
  expect(within(card(2)).getByText("Hidden")).toBeInTheDocument();
  expect(within(card(1)).queryByText("Hidden")).toBeNull();
});

test("thumbnail_above_the_first_slide", async () => {
  await show(
    deck([slide(1), slide(2)], {
      thumbnail: { mediaType: "image/png", dataBase64: "ZmFrZS10aHVtYg==" },
    }),
  );
  const img = screen.getByRole("img", { name: "Deck thumbnail" });
  expect(img).toHaveAttribute("src", "data:image/png;base64,ZmFrZS10aHVtYg==");
  const first = card(1);
  expect(first.contains(img)).toBe(false);
  expect(img.compareDocumentPosition(first) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test("slide_text_is_inert", async () => {
  const { container } = await show(
    deck([
      slide(1, {
        title: "<b>x</b>",
        blocks: [{ kind: "text", paragraphs: [{ level: 0, bullet: true, text: "<b>y</b>" }] }],
      }),
    ]),
  );
  expect(within(card(1)).getByText("<b>x</b>")).toBeInTheDocument();
  expect(within(card(1)).getByText("<b>y</b>")).toBeInTheDocument();
  expect(container.querySelector("b")).toBeNull();
});
