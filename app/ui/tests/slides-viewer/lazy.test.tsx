// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { FAILED_LINE, layoutFixture, mount, outlineOf, resetCore, stubLayout } from "./helpers";

const loaded = vi.hoisted(() => ({ slideView: 0 }));

vi.mock("../../src/viewer/slides/SlideView", () => {
  loaded.slideView += 1;
  return { default: () => null };
});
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

beforeEach(() => {
  localStorage.clear();
  resetCore();
  restoreLayout = stubLayout(960, 600);
});

afterEach(() => {
  cleanup();
  restoreLayout();
});

const srcDir: string = fileURLToPath(
  import.meta.url.replace(/tests\/slides-viewer\/[^/]+$/, "src/"),
);

const sources: [string, string][] = (readdirSync(srcDir, { recursive: true }) as string[])
  .map((p: string) => p.replaceAll("\\", "/"))
  .filter((p: string) => /\.(?:tsx?|jsx?|mjs)$/.test(p))
  .map((p: string) => [p, readFileSync(`${srcDir}${p}`, "utf8")]);

function staticImport(spec: string): RegExp {
  const s = `["']${spec}["']`;
  return new RegExp(
    `(?:^|\\n)\\s*(?:import(?!\\s+type\\b)|export(?!\\s+type\\b))\\b[^;]*?from\\s*${s}` +
      `|(?:^|\\n)\\s*import\\s*${s}|require\\(\\s*${s}\\s*\\)`,
  );
}

const dynamicImport = (spec: string) => new RegExp(`import\\(\\s*["']${spec}["']\\s*\\)`);

// The view's own modules, which only the lazy chunk may hold.
const DRAWING = "(?:SlideView|SlideCard|ShapeBox|TextBody|TableShape|usePicture|slides\\.css)";

test("slide_view_is_lazy", async () => {
  mount(new Error("fake layout failure"), outlineOf(layoutFixture("rho-layout")));
  expect(await screen.findByText(FAILED_LINE)).toBeInTheDocument();
  await act(() => new Promise<void>((resolve) => setTimeout(resolve, 50)));
  expect(loaded.slideView).toBe(0);

  const slot = sources.find(([p]) => p === "viewer/slides/SlideViewSlot.tsx");
  expect(slot, "viewer/slides/SlideViewSlot.tsx").toBeDefined();
  const slotText = (slot as [string, string])[1];
  expect(slotText).toMatch(dynamicImport(`\\./SlideView(?:\\.tsx?|\\.js)?`));
  expect(slotText).not.toMatch(staticImport(`\\./${DRAWING}(?:\\.tsx?|\\.js)?`));
  for (const [path, body] of sources) {
    if (path.startsWith("viewer/slides/")) continue;
    expect(body, path).not.toMatch(staticImport(`[^"']*slides/${DRAWING}(?:\\.tsx?|\\.js)?`));
  }
});
