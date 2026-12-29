import { expect, test, vi } from "vitest";
import { parseLinkTarget, pathTokens } from "../../src/chat/links";
import { DOTS } from "./helpers";

vi.mock("../../src/api", () => ({
  resolvePath: vi.fn(() => Promise.resolve(null)),
  openPath: vi.fn(),
  revealPath: vi.fn(),
}));

const at = (path: string, line: number | null = null) => ({ path, line });

test("markdown_links_with_file_targets_open (parse)", () => {
  for (const platform of ["mac", "linux"] as const) {
    expect(parseLinkTarget(`/work/reports/${DOTS}`, platform)).toEqual(at(`/work/reports/${DOTS}`));
    expect(parseLinkTarget("~/work/today.md", platform)).toEqual(at("~/work/today.md"));
    expect(parseLinkTarget("~\\work\\today.md", platform)).toEqual(at("~\\work\\today.md"));
    expect(parseLinkTarget("reports/summary.md", platform)).toEqual(at("reports/summary.md"));
    expect(parseLinkTarget("file:///work/notes/weekly.md", platform)).toEqual(
      at("/work/notes/weekly.md"),
    );
    expect(parseLinkTarget("file://localhost/work/notes/weekly.md", platform)).toEqual(
      at("/work/notes/weekly.md"),
    );
    expect(parseLinkTarget("file://fake-host/work/notes/weekly.md", platform)).toBeNull();
    expect(parseLinkTarget("", platform)).toBeNull();
  }
});

test("markdown_links_with_file_targets_open (parse, windows)", () => {
  expect(parseLinkTarget("file:///C:/work/reports/a.md", "windows")).toEqual(
    at("C:\\work\\reports\\a.md"),
  );
  expect(parseLinkTarget("file://fake-server/share/reports/a.md", "windows")).toEqual(
    at("\\\\fake-server\\share\\reports\\a.md"),
  );
  expect(parseLinkTarget("file:///C:/work/a%20b.md#L7", "windows")).toEqual(
    at("C:\\work\\a b.md", 7),
  );
  expect(parseLinkTarget("C:\\work\\reports\\a.md", "windows")).toEqual(
    at("C:\\work\\reports\\a.md"),
  );
  expect(parseLinkTarget("~\\work\\today.md", "windows")).toEqual(at("~\\work\\today.md"));
});

test("percent_escapes_are_decoded_once (parse)", () => {
  expect(parseLinkTarget("file:///work/a%20b.md", "mac")).toEqual(at("/work/a b.md"));
  expect(parseLinkTarget("reports/a%20b.md", "mac")).toEqual(at("reports/a b.md"));
  expect(parseLinkTarget("reports/a%2520b.md", "mac")).toEqual(at("reports/a%20b.md"));
  expect(parseLinkTarget("file:///work/a%2520b.md", "linux")).toEqual(at("/work/a%20b.md"));
  expect(parseLinkTarget("/work/%E2%9C%93-done.md", "mac")).toEqual(at("/work/\u2713-done.md"));

  const check = "\u2713";
  const fits = `/${"%E2%9C%93".repeat(1365)}`;
  expect(new TextEncoder().encode(`/${check.repeat(1365)}`).length).toBe(4096);
  expect(parseLinkTarget(fits, "mac")).toEqual(at(`/${check.repeat(1365)}`));
  expect(parseLinkTarget(`/${"a".repeat(4096)}`, "mac")).toBeNull();
  expect(parseLinkTarget(`${fits}x`, "mac")).toBeNull();
});

test("escaped_separators_refuse_the_target (parse)", () => {
  for (const platform of ["mac", "linux", "windows"] as const) {
    for (const href of [
      "reports%2Fsecret.md",
      "reports%2fsecret.md",
      "reports%5Csecret.md",
      "reports%5csecret.md",
      "reports/a%00b.md",
      "/work/reports%2F..%2Fsecret.md",
      "file:///work/reports%2Fsecret.md",
      "file:///work/a%5Cb.md",
      "file:///work/a%00b.md",
    ]) {
      expect(parseLinkTarget(href, platform), `${platform} ${href}`).toBeNull();
    }
  }
});

test("angle_targets_keep_spaces (parse)", () => {
  expect(parseLinkTarget("reports/a b.md", "mac")).toEqual(at("reports/a b.md"));
  expect(parseLinkTarget("/work/a b.md:3", "mac")).toEqual(at("/work/a b.md", 3));
});

test("line_suffixes_are_taken_off (parse)", () => {
  const rows: [string, string, number | null][] = [
    ["/work/src/a.ts", "/work/src/a.ts", null],
    ["/work/src/a.ts:12", "/work/src/a.ts", 12],
    ["/work/src/a.ts:12:3", "/work/src/a.ts", 12],
    ["/work/src/a.ts#L12", "/work/src/a.ts", 12],
    ["/work/src/a.ts#L12-L20", "/work/src/a.ts", 12],
    ["/work/src/a.ts#L12C3", "/work/src/a.ts", 12],
    ["src/a.ts:12", "src/a.ts", 12],
    ["~/work/a.ts#L12-L20", "~/work/a.ts", 12],
    ["file:///work/src/a.ts#L12", "/work/src/a.ts", 12],
    ["file:///work/src/a.ts:12:3", "/work/src/a.ts", 12],
    [`reports/${DOTS}:9`, `reports/${DOTS}`, 9],
  ];
  for (const [href, path, line] of rows) {
    expect(parseLinkTarget(href, "mac"), href).toEqual(at(path, line));
  }
});

test("names_with_double_dots_link (parse)", () => {
  expect(parseLinkTarget(`reports/${DOTS}`, "mac")).toEqual(at(`reports/${DOTS}`));
  expect(parseLinkTarget(`file:///work/reports/${DOTS}`, "linux")).toEqual(
    at(`/work/reports/${DOTS}`),
  );
  expect(parseLinkTarget("/work/notes.v2.final.md", "mac")).toEqual(at("/work/notes.v2.final.md"));

  const text = `Saved reports/${DOTS} and notes.v2.final.md today.`;
  const tokens = pathTokens(text);
  const plain = tokens.find((t) => t.text === `reports/${DOTS}`);
  expect(plain).toBeDefined();
  expect(plain?.path ?? plain?.text).toBe(`reports/${DOTS}`);
  expect(text.slice(plain?.start, plain?.end)).toBe(`reports/${DOTS}`);
  expect(tokens.map((t) => t.text)).toContain("notes.v2.final.md");
});

test("other_schemes_stay_inert (parse)", () => {
  for (const href of [
    "https://example.test/reports/a.md",
    "http://example.test/a.md",
    "mailto:fake@example.test",
    "javascript:alert(1)",
    "data:text/html,fake",
    "ftp://example.test/a.md",
    "fake-app://open/a.md",
  ]) {
    expect(parseLinkTarget(href, "mac"), href).toBeNull();
    expect(parseLinkTarget(href, "windows"), href).toBeNull();
  }
  const tokens = pathTokens("See https://example.test/reports/a.md and mailto:fake@example.test.");
  expect(tokens.some((t) => t.text.includes("example.test"))).toBe(false);
});

test("file_urls_in_text_link (parse)", () => {
  const url = `file:///work/reports/${DOTS}`;
  const text = `Saved to ${url}. And (file:///work/a%20b.md), then file://localhost/work/c.md:4 too.`;
  const tokens = pathTokens(text);

  const first = tokens.find((t) => t.text === url);
  expect(first).toBeDefined();
  expect(first?.path).toBe(`/work/reports/${DOTS}`);
  expect(text.slice(first?.start, first?.end)).toBe(url);

  const spaced = tokens.find((t) => t.text === "file:///work/a%20b.md");
  expect(spaced).toBeDefined();
  expect(spaced?.path).toBe("/work/a b.md");
  expect(text.slice(spaced?.start, spaced?.end)).toBe("file:///work/a%20b.md");

  const local = tokens.find((t) => t.text.startsWith("file://localhost/work/c.md"));
  expect(local).toBeDefined();
  expect(local?.path?.startsWith("/work/c.md")).toBe(true);

  const plain = pathTokens("Look at src/beta.ts:42 now.");
  expect(plain.map((t) => t.text)).toEqual(["src/beta.ts:42"]);
  expect(plain[0]?.path ?? plain[0]?.text).toBe("src/beta.ts:42");
});
