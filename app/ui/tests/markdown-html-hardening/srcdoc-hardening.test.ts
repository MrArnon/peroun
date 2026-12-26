import { expect, test } from "vitest";
import { FRAME_CSP, withCsp } from "../../src/viewer/frame/srcdoc";

const META = `<meta http-equiv="Content-Security-Policy" content="${FRAME_CSP}">`;

test("leading_whitespace_is_scanned_in_linear_time", () => {
  for (const lead of [" ".repeat(100000), "\n  ".repeat(5000), "<!---->\n ".repeat(5000)]) {
    const started = performance.now();
    expect(withCsp(`${lead}<p>x`)).toBe(`${META}${lead}<p>x`);
    expect(performance.now() - started).toBeLessThan(500);
  }
  const spaced = "\n  ".repeat(5000);
  expect(withCsp(`${spaced}<head><p>x`)).toBe(`${spaced}<head>${META}<p>x`);
});

test("custom_elements_are_not_head_html_or_doctype", () => {
  expect(withCsp("<head-x><img src=x>")).toBe(`${META}<head-x><img src=x>`);
  expect(withCsp("<html-x><head><p>")).toBe(`${META}<html-x><head><p>`);
  expect(withCsp("<!doctypex html><p>")).toBe(`${META}<!doctypex html><p>`);
  expect(withCsp("<html/><head/><p>")).toBe(`<html/><head/>${META}<p>`);
  expect(withCsp("<html>\n<head>")).toBe(`<html>\n<head>${META}`);
});

test("an_unclosed_comment_or_tag_falls_back_to_the_start", () => {
  expect(withCsp("<!-- open <head>")).toBe(`${META}<!-- open <head>`);
  expect(withCsp(`<head${" ".repeat(100000)}`)).toBe(`${META}<head${" ".repeat(100000)}`);
});
