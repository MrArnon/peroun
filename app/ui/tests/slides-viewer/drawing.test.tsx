import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { box, layoutDeck, layoutSlide, para, run, textBody } from "./deck";
import {
  card,
  control,
  expectPlace,
  filled,
  findCard,
  hex,
  layoutFixture,
  mount,
  notesShown,
  notesToggle,
  placeOf,
  px,
  resetCore,
  shapeOf,
  slideBoxes,
  stubBlobUrls,
  stubLayout,
  styled,
  transformsOf,
} from "./helpers";

vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());
vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  viewerBytes: vi.fn(),
  slidesRead: vi.fn(),
  slidesLayout: vi.fn(),
  slidesMedia: vi.fn(),
}));
vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  viewerOpenDefault: vi.fn(),
}));

let restoreLayout: () => void = () => {};
let urls: ReturnType<typeof stubBlobUrls>;

beforeEach(() => {
  localStorage.clear();
  resetCore();
  urls = stubBlobUrls();
});

afterEach(() => {
  cleanup();
  urls.restore();
  restoreLayout();
  restoreLayout = () => {};
});

const view = (w: number, h: number) => {
  restoreLayout = stubLayout(w, h);
};

// The placed shape whose fill is `colour` on slide `n`.
async function shapeFilled(n: number, colour: string) {
  const article = await findCard(n);
  await waitFor(() => expect(filled(article, colour).length).toBeGreaterThan(0));
  const inner = filled(article, colour)[0];
  return { article, inner, shape: shapeOf(inner, article) };
}

test("slides_scale_to_width_and_fit", async () => {
  view(960, 400);
  const shape = box({ x: 1_270_000, y: 635_000, w: 6_350_000, h: 3_175_000, fill: "#336699" });
  mount(
    layoutDeck([layoutSlide(1, { shapes: [shape] })], { width: 12_192_000, height: 6_858_000 }),
  );
  const ratio = 12_192_000 / 6_858_000;

  let found = await shapeFilled(1, "#336699");
  // Fit width: scale 960 / 12,192,000, so a pixel is 12,700 EMU.
  expectPlace(placeOf(found.shape, found.article), { left: 100, top: 50, width: 500, height: 250 });
  const wide = slideBoxes(found.article, ratio);
  expect(wide.some((b) => Math.abs(b.width - 960) <= 0.5 && Math.abs(b.height - 540) <= 0.5)).toBe(
    true,
  );

  fireEvent.click(control("Fit slide"));
  const s = 400 / 6_858_000;
  await waitFor(async () => {
    found = await shapeFilled(1, "#336699");
    expectPlace(placeOf(found.shape, found.article), {
      left: 1_270_000 * s,
      top: 635_000 * s,
      width: 6_350_000 * s,
      height: 3_175_000 * s,
    });
  });
  const fitted = slideBoxes(found.article, ratio);
  expect(
    fitted.some((b) => Math.abs(b.height - 400) <= 0.5 && Math.abs(b.width - 400 * ratio) <= 0.5),
  ).toBe(true);

  fireEvent.click(control("Fit width"));
  await waitFor(async () => {
    found = await shapeFilled(1, "#336699");
    expect(px(found.shape.style.width)).toBeCloseTo(500, 0);
  });
});

const FLIP_X = /scaleX\(\s*-1\s*\)|scale\(\s*-1\s*,\s*1\s*\)|rotateY\(\s*180deg\s*\)/;
const FLIP_Y = /scaleY\(\s*-1\s*\)|scale\(\s*-?[\d.]+\s*,\s*-1\s*\)|rotateX\(\s*180deg\s*\)/;

// The sigma deck is 9,144,000 EMU wide; at 960 px a pixel is 9,525 EMU.
test("shapes_draw_at_their_place", async () => {
  view(960, 600);
  mount(layoutFixture("sigma-shapes"));

  const turned = await shapeFilled(3, "#f59e0b");
  expectPlace(placeOf(turned.shape, turned.article), {
    left: 288,
    top: 240,
    width: 384,
    height: 192,
  });
  const transform = transformsOf(turned.inner, turned.shape);
  expect(transform).toMatch(/rotate\(\s*90deg\s*\)/);
  expect(transform).toMatch(FLIP_X);
  expect(transform).not.toMatch(FLIP_Y);
  const bordered = styled(turned.inner, "border-top-width", turned.article);
  expect(bordered).not.toBeNull();
  expect(px((bordered as HTMLElement).style.borderTopWidth)).toBeCloseTo(25_400 / 9_525, 1);
  expect(hex((bordered as HTMLElement).style.borderTopColor)).toBe("#ffffff");

  const ellipse = await shapeFilled(1, "#00b050");
  expect(styled(ellipse.inner, "border-radius", ellipse.article)?.style.borderRadius).toBe("50%");
});

const isBold = (weight: string) => weight === "bold" || Number(weight) >= 600;

const families = (el: HTMLElement) =>
  el.style.fontFamily.split(",").map((f) => f.trim().replace(/^["']|["']$/g, ""));

function runStyle(text: string, article: HTMLElement) {
  const el = within(article).getByText(text);
  const value = (prop: string) => styled(el, prop, article)?.style.getPropertyValue(prop) ?? "";
  const family = styled(el, "font-family", article);
  return {
    el,
    size: px(value("font-size")),
    weight: value("font-weight"),
    style: value("font-style"),
    decoration: `${value("text-decoration")} ${value("text-decoration-line")}`,
    colour: hex(value("color")),
    families: family ? families(family) : [],
    align: value("text-align"),
    indent: px(value("margin-left")),
  };
}

// The paragraph holding a run: the nearest element around it with more text than the run.
function paragraphText(el: HTMLElement): string {
  const own = el.textContent ?? "";
  for (let at = el.parentElement; at; at = at.parentElement) {
    const text = at.textContent ?? "";
    if (text.trim() !== own.trim()) return text.trim();
  }
  return own.trim();
}

test("text_runs_style", async () => {
  view(960, 600);
  const rho = layoutFixture("rho-layout");
  const slanted = box({
    x: 914_400,
    y: 914_400,
    w: 4_572_000,
    h: 914_400,
    text: textBody(
      [
        para(
          [
            run("Fake slanted run", {
              size: 24,
              italic: true,
              underline: true,
              colour: "#123456",
            }),
          ],
          { align: "right" },
        ),
      ],
      { fontScale: 0.5 },
    ),
  });
  mount({ ...rho, slides: [...rho.slides, layoutSlide(2, { shapes: [slanted] })] });

  const first = await findCard(1);
  await within(first).findByText("Fake quarterly review");
  // A point is 12,700 EMU; at 960 px over 9,144,000 EMU a pixel is 9,525 EMU.
  const pt = 12_700 / 9_525;

  const title = runStyle("Fake quarterly review", first);
  expect(title.size).toBeCloseTo(44 * pt, 1);
  expect(isBold(title.weight)).toBe(false);
  expect(title.colour).toBe("#000000");
  expect(title.families[0]).toBe("Calibri");
  expect(title.families).toContain("sans-serif");
  expect(title.align).toBe("center");

  const accent = runStyle("Darker accent", first);
  expect(accent.size).toBeCloseTo(20 * pt, 1);
  expect(isBold(accent.weight)).toBe(true);
  expect(accent.colour).toBe("#376092");
  expect(accent.families[0]).toBe("Arial");
  expect(accent.families).toContain("sans-serif");

  const point = runStyle("First fake point", first);
  expect(point.size).toBeCloseTo(32 * pt, 1);
  expect(point.indent).toBeCloseTo(342_900 / 9_525, 1);
  expect(paragraphText(point.el)).toMatch(/^•\s*First fake point$/);
  const detail = runStyle("Second fake point", first);
  expect(detail.size).toBeCloseTo(28 * pt, 1);
  expect(detail.indent).toBeCloseTo(742_950 / 9_525, 1);
  expect(paragraphText(detail.el)).toMatch(/^–\s*Second fake point$/);
  const bullet = [...first.querySelectorAll("*")].some((el) =>
    [...el.childNodes].some((n) => n.nodeType === Node.TEXT_NODE && n.textContent?.trim() === "•"),
  );
  expect(bullet).toBe(true);

  const second = card(2);
  const slant = runStyle("Fake slanted run", second);
  expect(slant.size).toBeCloseTo(24 * pt * 0.5, 1);
  expect(slant.style).toBe("italic");
  expect(slant.decoration).toContain("underline");
  expect(isBold(slant.weight)).toBe(false);
  expect(slant.colour).toBe("#123456");
  expect(slant.families).toContain("sans-serif");
  expect(slant.align).toBe("right");
  expect(point.style).not.toBe("italic");
  expect(point.decoration).not.toContain("underline");
});

// A table cell: a table cell element, or a grid item (its parent laid out as a grid).
function cellOf(el: HTMLElement, article: HTMLElement): HTMLElement {
  for (let at: HTMLElement | null = el; at && at !== article; at = at.parentElement) {
    if (at.tagName === "TD" || at.tagName === "TH") return at;
    if (at.style.gridColumn || at.style.gridRow || at.style.gridArea) return at;
    const parent = at.parentElement?.style;
    if (parent?.display.includes("grid") || parent?.gridTemplateColumns) return at;
  }
  throw new Error(`no cell holds ${el.textContent}`);
}

function spanOf(cell: HTMLElement, axis: "column" | "row"): number {
  if (cell.tagName === "TD" || cell.tagName === "TH") {
    const td = cell as HTMLTableCellElement;
    return axis === "column" ? td.colSpan : td.rowSpan;
  }
  const value = axis === "column" ? cell.style.gridColumn : cell.style.gridRow;
  const span = value.match(/span\s+(\d+)/);
  if (span) return Number(span[1]);
  const range = value.match(/^\s*(\d+)\s*\/\s*(\d+)\s*$/);
  return range ? Number(range[2]) - Number(range[1]) : 1;
}

function cellsOf(cell: HTMLElement): HTMLElement[] {
  if (cell.tagName === "TD" || cell.tagName === "TH") {
    return [...(cell.closest("table")?.querySelectorAll<HTMLElement>("td, th") ?? [])];
  }
  return [...(cell.parentElement?.children ?? [])] as HTMLElement[];
}

const pxList = (value: string) => (value.match(/-?[\d.]+px/g) ?? []).map(px);

function tracks(cell: HTMLElement, axis: "column" | "row"): number[] {
  const grid = cell.tagName === "TD" || cell.tagName === "TH" ? null : cell.parentElement;
  if (grid) {
    return pxList(axis === "column" ? grid.style.gridTemplateColumns : grid.style.gridTemplateRows);
  }
  const table = cell.closest("table") as HTMLTableElement;
  if (axis === "column") {
    return [...table.querySelectorAll<HTMLElement>("col")].map((c) => px(c.style.width));
  }
  return [...table.querySelectorAll<HTMLElement>("tr")].map((r) => px(r.style.height));
}

test("tables_and_groups", async () => {
  view(960, 600);
  mount(layoutFixture("sigma-shapes"));
  const first = await findCard(1);
  const across = cellOf(await within(first).findByText("Merged across"), first);
  const down = cellOf(within(first).getByText("Merged down"), first);

  expect(spanOf(across, "column")).toBe(2);
  expect(spanOf(across, "row")).toBe(1);
  expect(spanOf(down, "column")).toBe(1);
  expect(spanOf(down, "row")).toBe(2);
  for (const text of ["C", "B2", "C2", "B3", "C3"]) {
    const cell = cellOf(within(first).getByText(text), first);
    expect(spanOf(cell, "column"), text).toBe(1);
    expect(spanOf(cell, "row"), text).toBe(1);
  }
  // Nine grid places, two of them covered by the merges, which draw nothing.
  expect(cellsOf(across)).toHaveLength(7);
  expect(cellsOf(across)).toContain(down);

  const b2 = cellOf(within(first).getByText("B2"), first);
  expect(filled(first, "#fff2cc").some((el) => el === b2 || b2.contains(el))).toBe(true);
  expect(tracks(across, "column")).toEqual([192, 192, 192].map((w) => expect.closeTo(w, 0)));
  expect(tracks(across, "row")).toEqual([48, 48, 48].map((h) => expect.closeTo(h, 0)));

  let table: HTMLElement | null = shapeOf(across, first);
  while (table && Math.abs(px(table.style.width) - 576) > 0.5) {
    const up: HTMLElement | null = table.parentElement;
    table = up && first.contains(up) && up !== first ? shapeOf(up, first) : null;
  }
  expect(table, "the table's placed box").not.toBeNull();
  expectPlace(placeOf(table as HTMLElement, first), {
    left: 192,
    top: 408,
    width: 576,
    height: 144,
  });

  // The group's children arrive in slide EMUs and draw there.
  const rect = (await shapeFilled(1, "#ff0000")).shape;
  expectPlace(placeOf(rect, first), { left: 192, top: 144, width: 192, height: 96 });
  const ellipse = (await shapeFilled(1, "#00b050")).shape;
  expectPlace(placeOf(ellipse, first), { left: 384, top: 240, width: 192, height: 96 });
});

test("missing_shapes_are_labelled", async () => {
  view(960, 600);
  mount(layoutFixture("tau-content"));
  const first = await findCard(1);
  const label = await within(first).findByText("Chart not shown");
  expectPlace(placeOf(shapeOf(label, first), first), {
    left: 480,
    top: 288,
    width: 384,
    height: 288,
  });
  expect(within(first).getByText("Fallback text")).toBeInTheDocument();
});

test("slide_text_is_inert", async () => {
  view(960, 600);
  const hostile = "<img src=x onerror=globalThis.fakeSlideHit=1>";
  const bad = "red;background:url(x)";
  const { container } = mount(
    layoutDeck([
      layoutSlide(1, {
        background: { colour: bad },
        shapes: [
          box({
            fill: bad,
            line: { colour: bad, width: 12_700 },
            text: textBody([para([run(hostile, { colour: bad })])]),
          }),
          box({ x: 1_828_800, fill: "#ABCDEF", text: textBody([para([run("Fake upper fill")])]) }),
        ],
      }),
    ]),
  );
  const first = await findCard(1);
  await within(first).findByText(hostile);
  expect(container.querySelector("img")).toBeNull();
  expect((globalThis as unknown as Record<string, unknown>).fakeSlideHit).toBeUndefined();

  const run0 = runStyle(hostile, first);
  expect(run0.colour).toBe("");
  for (const el of [first, ...first.querySelectorAll<HTMLElement>("*")]) {
    const style = el.getAttribute("style") ?? "";
    expect(style, el.tagName).not.toMatch(/url\(|\bred\b/i);
    expect(hex(el.style.backgroundColor ?? "")).not.toBe("#abcdef");
  }
});

test("hidden_slides_and_notes", async () => {
  view(960, 600);
  const sigma = mount(layoutFixture("sigma-shapes"));
  const hidden = await findCard(3);
  expect(within(hidden).getByText("Hidden")).toBeInTheDocument();
  expect(within(card(1)).queryByText("Hidden")).toBeNull();
  expect(within(card(2)).queryByText("Hidden")).toBeNull();
  sigma.unmount();

  mount(layoutFixture("tau-content"));
  const first = await findCard(1);
  await within(first).findByText("Fallback text");
  const fold = notesToggle(first);
  if (fold.tagName !== "SUMMARY") expect(fold).toHaveAttribute("aria-expanded", "false");
  expect(notesShown(first, "Fake speaker note")).toBe(false);
  fireEvent.click(fold);
  expect(notesShown(first, "Fake speaker note")).toBe(true);
  expect(screen.queryByText("Hidden")).toBeNull();
});
