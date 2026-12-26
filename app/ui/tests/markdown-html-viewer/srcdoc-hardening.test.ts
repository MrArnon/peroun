import { expect, test } from "vitest";
import { FRAME_CSP, withCsp } from "../../src/viewer/frame/srcdoc";

const META = `<meta http-equiv="Content-Security-Policy" content="${FRAME_CSP}">`;

test("leading_tokens_are_scanned_in_linear_time", () => {
  const leads = [
    " ".repeat(100000),
    "\n  ".repeat(5000),
    "<!---->\n ".repeat(5000),
    "<!---->".repeat(200000),
    "<!-- a --!>".repeat(200000),
    "<!doctype html>".repeat(100000),
  ];
  for (const lead of leads) {
    const started = performance.now();
    const out = withCsp(`${lead}<p>x`);
    expect(out.indexOf(META)).toBe(lead.startsWith("<!doctype") ? 15 : 0);
    expect(performance.now() - started).toBeLessThan(500);
  }
  const spaced = "\n  ".repeat(5000);
  expect(withCsp(`${spaced}<head><p>x`)).toBe(`${spaced}<head>${META}<p>x`);
});

test("custom_elements_are_not_head_or_html", () => {
  expect(withCsp("<head-x><img src=x>")).toBe(`${META}<head-x><img src=x>`);
  expect(withCsp("<html-x><head><p>")).toBe(`${META}<html-x><head><p>`);
  expect(withCsp("<html/><head/><p>")).toBe(`<html/><head/>${META}<p>`);
  expect(withCsp("<html>\n<head>")).toBe(`<html>\n<head>${META}`);
});

test("an_unclosed_comment_or_tag_falls_back_to_the_start", () => {
  expect(withCsp("<!-- open <head>")).toBe(`${META}<!-- open <head>`);
  expect(withCsp(`<head${" ".repeat(100000)}`)).toBe(`${META}<head${" ".repeat(100000)}`);
});

function metaParent(html: string): string | undefined {
  const doc = new DOMParser().parseFromString(withCsp(html), "text/html");
  const metas = doc.querySelectorAll('meta[http-equiv="Content-Security-Policy"]');
  expect(metas).toHaveLength(1);
  expect(doc.head.firstElementChild).toBe(metas[0]);
  return metas[0].parentElement?.localName;
}

test("the_meta_lands_first_in_head_where_the_parser_puts_it", () => {
  const hostile = [
    "<!--><img src=a>--><head>",
    "<!---><img src=a>--><head>",
    "<!-- a --!><img src=a> --><head>",
    "\u00a0<head><img src=a>",
    "\u2028<head><img src=a>",
    "\ufeff<head><img src=a>",
    "\u000b<head><img src=a>",
    "<head\u000b><img src=a>",
    "<head\u00a0x><img src=a>",
    "<html\u00a0x><head><img src=a>",
    '<head title=">"><img src=a>',
    "<head title='>'><img src=a>",
    "<head a=\"x\"'>'><img src=a>",
    '<html lang=">"><head><img src=a>',
    '<!doctype html "x>"><img src=a>',
    "<!---!><img src=a>--><head>",
    "<!--!><img src=a>--><head>",
    "<!--<!--><img src=a>--><head>",
    "<head\0><img src=a>",
    "<HEAD\tid=x/><img src=a>",
    "<!doctypex html><img src=a>",
    "<html/x><head><img src=a>",
  ];
  for (const html of hostile) expect(metaParent(html), html).toBe("head");
});

test("the_scanner_follows_comment_and_attribute_ends", () => {
  expect(withCsp("<!--><head>")).toBe(`<!--><head>${META}`);
  expect(withCsp("<!---><head>")).toBe(`<!---><head>${META}`);
  expect(withCsp("<!-- a --!><head>")).toBe(`<!-- a --!><head>${META}`);
  expect(withCsp("<!-- a --!> <head>")).toBe(`<!-- a --!> <head>${META}`);
  expect(withCsp('<head title=">">x')).toBe(`<head title=">">${META}x`);
  expect(withCsp("<head a = 'b>c' d=e>x")).toBe(`<head a = 'b>c' d=e>${META}x`);
  expect(withCsp('<head a"b=">">x')).toBe(`<head a"b=">">${META}x`);
  expect(withCsp('<head a=b"c>x')).toBe(`<head a=b"c>${META}x`);
  expect(withCsp("\r\n\f\t<head>")).toBe(`\r\n\f\t<head>${META}`);
  expect(withCsp("\u00a0<head>")).toBe(`${META}\u00a0<head>`);
  expect(withCsp("<head\u000b>")).toBe(`${META}<head\u000b>`);
  expect(withCsp("<!doctypex html><p>")).toBe(`<!doctypex html>${META}<p>`);
  expect(withCsp("<head title='open")).toBe(`${META}<head title='open`);
});
