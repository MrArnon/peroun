import { afterEach, expect, test } from "vitest";
import { bareControls } from "./bareControls";

type Look = Partial<{
  border: string;
  width: string;
  background: string;
  display: string;
  visibility: string;
}>;

const APP: Look = { border: "solid", width: "1px", background: "rgb(30, 30, 30)" };

function synthetic(looks: Record<string, Look>) {
  return (el: Element) => {
    const look = looks[el.id] ?? { border: "none", width: "0px", background: "rgba(0, 0, 0, 0)" };
    const style: Record<string, string> = {
      display: look.display ?? "block",
      visibility: look.visibility ?? "visible",
      backgroundColor: look.background ?? "rgba(0, 0, 0, 0)",
    };
    for (const side of ["Top", "Right", "Bottom", "Left"]) {
      style[`border${side}Style`] = look.border ?? "none";
      style[`border${side}Width`] = look.width ?? "0px";
    }
    return style as unknown as CSSStyleDeclaration;
  };
}

afterEach(() => {
  document.body.innerHTML = "";
});

const ids = (els: Element[]) => els.map((e) => e.id);

test("bare_controls_finds_the_browser_look", () => {
  document.body.innerHTML = `
    <button id="outset"></button>
    <input id="inset" type="text">
    <button id="face"></button>
    <select id="app-select"></select>
    <textarea id="app-area"></textarea>
    <button id="app-button"></button>
    <button id="ring"></button>`;
  const style = synthetic({
    outset: { border: "outset", width: "2px", background: "rgb(30, 30, 30)" },
    inset: { border: "inset", width: "2px", background: "rgb(255, 255, 255)" },
    face: { border: "solid", width: "2px", background: "rgb(239, 239, 239)" },
    "app-select": APP,
    "app-area": APP,
    "app-button": APP,
    ring: { border: "solid", width: "2px", background: "rgb(30, 30, 30)" },
  });
  expect(ids(bareControls(document.body, style))).toEqual(["outset", "inset", "face"]);
});

test("bare_controls_skips_hidden_and_own_look_controls", () => {
  document.body.innerHTML = `
    <button id="gone"></button>
    <button id="unseen"></button>
    <div id="closed"><button id="inside"></button></div>
    <input id="secret" type="hidden">
    <input id="tick" type="checkbox">
    <input id="pick" type="radio">
    <input id="slide" type="range">
    <select id="shown"></select>`;
  const old: Look = { border: "outset", width: "2px", background: "buttonface" };
  const style = synthetic({
    gone: { ...old, display: "none" },
    unseen: { ...old, visibility: "hidden" },
    closed: { display: "none" },
    inside: old,
    secret: old,
    tick: old,
    pick: old,
    slide: old,
    shown: { border: "inset", width: "1px", background: "rgb(255, 255, 255)" },
  });
  expect(ids(bareControls(document.body, style))).toEqual(["shown"]);
  expect(bareControls(document.getElementById("closed") as Element, style)).toEqual([]);
});
