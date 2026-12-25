// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import { FRAME_CSP, withCsp } from "../../src/viewer/frame/srcdoc";

const POLICY = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:";
const META = `<meta http-equiv="Content-Security-Policy" content="${POLICY}">`;

const hostileUrl = import.meta.url.replace(
  /app\/ui\/tests\/markdown-html-viewer\/srcdoc\.test\.ts$/,
  "fixtures/viewers/hostile.html",
);
const hostile: string = readFileSync(fileURLToPath(hostileUrl), "utf8");

function firstHeadElement(html: string): Element | null {
  return new DOMParser().parseFromString(html, "text/html").head.firstElementChild;
}

test("csp_meta_comes_first", () => {
  expect(FRAME_CSP).toBe(POLICY);
  const out = withCsp(hostile);
  expect(out).toBe(hostile.replace("<head>", `<head>${META}`));

  const first = firstHeadElement(out);
  expect(first?.tagName).toBe("META");
  expect(first?.getAttribute("http-equiv")).toBe("Content-Security-Policy");
  expect(first?.getAttribute("content")).toBe(POLICY);
  expect(out.split("Content-Security-Policy")).toHaveLength(2);
});

test("csp_meta_with_and_without_a_head", () => {
  const head = "<!DOCTYPE html><HTML><Head lang=x>";
  const rest = "<title>t</title></Head><body>b</body></HTML>";
  expect(withCsp(head + rest)).toBe(head + META + rest);
  expect(withCsp("<p>x")).toBe(`${META}<p>x`);
  expect(withCsp("<!doctype html><p>x")).toBe(`<!doctype html>${META}<p>x`);

  const spaced = '<!-- fake -->\n<html\n  lang="en">\n  <HEAD\n  data-x="1" >';
  expect(withCsp(`${spaced}<title>t</title>`)).toBe(`${spaced}${META}<title>t</title>`);
  expect(withCsp("<header>x</header>")).toBe(`${META}<header>x</header>`);
  expect(withCsp("<p>a</p><head></head>")).toBe(`${META}<p>a</p><head></head>`);
  expect(withCsp("<!DOCTYPE html>\n<body><head>")).toBe(`<!DOCTYPE html>${META}\n<body><head>`);

  for (const html of [head + rest, "<p>x", "<!doctype html><p>x", `${spaced}<title>t</title>`]) {
    const first = firstHeadElement(withCsp(html));
    expect(first?.getAttribute("http-equiv")).toBe("Content-Security-Policy");
  }
});
