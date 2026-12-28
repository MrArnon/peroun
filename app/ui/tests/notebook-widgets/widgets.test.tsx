import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { NotebookOutput } from "../../src/api";
import { FRAME_CSP } from "../../src/viewer/frame/srcdoc";
import { notebookRead } from "../../src/viewer/viewerApi";
import { code, mount, notebook } from "../notebook-viewer/helpers";
import { resetList } from "../notebook-viewer/mocks";
import {
  before,
  commonAncestor,
  controls,
  injectNotebookCss,
  inputValues,
  marked,
  node,
  stillControl,
  textHosts,
  widget,
} from "./helpers";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  notebookRead: vi.fn(),
}));
vi.mock("../../src/viewer/tokens/CodeBlock", async () => ({
  CodeBlock: (await import("../notebook-viewer/mocks")).CodeBlockMock,
}));
vi.mock("react-virtuoso", async () => ({
  Virtuoso: (await import("../notebook-viewer/mocks")).FakeVirtuoso,
}));

const NOTE = "Saved state; not interactive";
const SECRET = "fake-not-a-secret";

let style: HTMLStyleElement | null = null;
beforeEach(() => {
  resetList();
  vi.mocked(notebookRead).mockReset();
  style = injectNotebookCss();
});
afterEach(() => {
  cleanup();
  style?.remove();
});

async function group(cell: HTMLElement, name: string): Promise<HTMLElement> {
  const found = await within(cell).findByRole("group", { name });
  expect(found.tabIndex).toBe(0);
  for (const control of controls(found)) expect(stillControl(control)).toBe(true);
  return found;
}

function shows(root: Element, text: string): boolean {
  return textHosts(root, text).length > 0;
}

function showsValue(root: Element, text: string): boolean {
  return shows(root, text) || inputValues(root).includes(text);
}

function choices(root: Element, options: string[], selected: number) {
  options.forEach((option, i) => {
    const hosts = textHosts(root, option);
    expect(hosts.length).toBeGreaterThan(0);
    expect(hosts.some((h) => marked(h, root))).toBe(i === selected);
  });
}

function text(value: string): NotebookOutput {
  return { kind: "text", stream: "stdout", text: value, spans: null };
}

test("widgets_draw_as_still_controls", async () => {
  const pick = ["fake-opt-a", "fake-opt-b", "fake-opt-c"];
  const { articles } = await mount(
    notebook([
      code([
        widget(node("IntSlider", { label: "Fake speed", value: 5, min: 0, max: 10 })),
        widget(node("IntProgress", { label: "Fake progress", value: 3, min: 0, max: 9 })),
        widget(node("IntText", { label: "Fake count", value: 42 })),
        widget(node("Text", { label: "Fake name", value: "fake-text-value" })),
        widget(node("Textarea", { label: "Fake notes", value: "fake-area-value" })),
        widget(node("Password", { label: "Fake password", value: SECRET })),
        widget(node("Checkbox", { label: "Fake check", value: true })),
        widget(node("ToggleButton", { label: "Fake toggle", value: false })),
        widget(node("Dropdown", { label: "Fake pick", options: pick, selected: [1] })),
        widget(
          node("RadioButtons", {
            label: "Fake radio",
            options: ["fake-radio-a", "fake-radio-b"],
            selected: [0],
          }),
        ),
        widget(
          node("Select", {
            label: "Fake select",
            options: ["fake-sel-a", "fake-sel-b"],
            selected: [1],
          }),
        ),
        widget(
          node("ToggleButtons", {
            label: "Fake toggles",
            options: ["fake-tog-a", "fake-tog-b"],
            selected: [1],
          }),
        ),
        widget(node("Label", { value: "fake label text" })),
        widget(node("Button", { label: "Fake run" })),
        widget(
          node("Image", { image: { mediaType: "image/png", dataBase64: "ZmFrZS13aWRnZXQ=" } }),
        ),
      ]),
    ]),
  );
  const cell = articles[0];

  const speed = await group(cell, "Fake speed");
  const slider = within(speed).getByRole("slider");
  expect(slider).toBeDisabled();
  expect(slider.getAttribute("type")).toBe("range");
  for (const value of ["5", "0", "10"]) expect(shows(speed, value)).toBe(true);

  const progress = await group(cell, "Fake progress");
  expect(progress.querySelector("progress")).not.toBeNull();

  for (const [name, value] of [
    ["Fake count", "42"],
    ["Fake name", "fake-text-value"],
    ["Fake notes", "fake-area-value"],
  ]) {
    const field = await group(cell, name);
    expect(field.querySelector("input, textarea")).not.toBeNull();
    expect(showsValue(field, value)).toBe(true);
  }
  expect((await group(cell, "Fake notes")).querySelector("textarea")).not.toBeNull();

  const password = await group(cell, "Fake password");
  expect(controls(password).length).toBeGreaterThan(0);
  expect(document.body.innerHTML).not.toContain(SECRET);
  expect(inputValues(cell)).not.toContain(SECRET);

  const check = await group(cell, "Fake check");
  expect(
    check.querySelector(
      'input[type="checkbox"]:checked, [aria-pressed="true"], [aria-checked="true"]',
    ),
  ).not.toBeNull();
  const toggle = await group(cell, "Fake toggle");
  expect(
    toggle.querySelector('input[type="checkbox"]:not(:checked), [aria-pressed="false"]'),
  ).not.toBeNull();
  expect(controls(toggle).length).toBeGreaterThan(0);

  choices(await group(cell, "Fake pick"), pick, 1);
  choices(await group(cell, "Fake radio"), ["fake-radio-a", "fake-radio-b"], 0);
  choices(await group(cell, "Fake select"), ["fake-sel-a", "fake-sel-b"], 1);
  const toggles = await group(cell, "Fake toggles");
  choices(toggles, ["fake-tog-a", "fake-tog-b"], 1);
  expect(within(toggles).getAllByRole("button")).toHaveLength(2);

  expect(shows(cell, "fake label text")).toBe(true);
  const run = await group(cell, "Fake run");
  expect(within(run).getByRole("button", { name: "Fake run" })).toBeDisabled();

  const image = within(cell)
    .getAllByRole("img")
    .find((img) => img.getAttribute("src") === "data:image/png;base64,ZmFrZS13aWRnZXQ=");
  expect(image).toBeDefined();
});

test("containers_and_tabs_lay_out", async () => {
  const label = (value: string) => node("Label", { value });
  const { articles } = await mount(
    notebook([
      code([
        widget(
          node("HBox", {
            children: [
              node("IntSlider", { label: "Fake left", value: 1, min: 0, max: 5 }),
              node("IntSlider", { label: "Fake right", value: 2, min: 0, max: 5 }),
            ],
          }),
        ),
        widget(node("VBox", { children: [label("fake-col-a"), label("fake-col-b")] })),
        widget(
          node("Tab", {
            titles: ["Fake tab one", "Fake tab two"],
            selected: [1],
            children: [label("fake-panel-one"), label("fake-panel-two")],
          }),
        ),
        widget(
          node("Accordion", {
            titles: ["Fake section one", "Fake section two"],
            children: [label("fake-acc-one"), label("fake-acc-two")],
          }),
        ),
        widget(
          node("Stack", {
            selected: [1],
            children: [label("fake-stack-zero"), label("fake-stack-one")],
          }),
        ),
        widget(node("Output", { outputs: [text("fake output widget line\n")] })),
      ]),
    ]),
  );
  const cell = articles[0];

  const row = commonAncestor(await group(cell, "Fake left"), await group(cell, "Fake right"));
  expect(row).not.toBeNull();
  expect(getComputedStyle(row as Element).display).toMatch(/flex/);
  expect(["", "row"]).toContain(getComputedStyle(row as Element).flexDirection);

  const column = commonAncestor(
    textHosts(cell, "fake-col-a")[0],
    textHosts(cell, "fake-col-b")[0],
  ) as Element;
  expect(getComputedStyle(column).display).toMatch(/flex/);
  expect(getComputedStyle(column).flexDirection).toBe("column");

  underTitles(cell, ["Fake tab one", "Fake tab two"], ["fake-panel-one", "fake-panel-two"]);
  underTitles(cell, ["Fake section one", "Fake section two"], ["fake-acc-one", "fake-acc-two"]);
  for (const title of ["Fake section one", "Fake section two"]) {
    const headed = textHosts(cell, title).some((h) =>
      h.closest('h1, h2, h3, h4, h5, h6, [role="heading"], summary, legend'),
    );
    expect(headed).toBe(true);
  }

  expect(shows(cell, "fake-stack-one")).toBe(true);
  expect(shows(cell, "fake-stack-zero")).toBe(false);
  expect(shows(cell, "fake output widget line")).toBe(true);
});

function underTitles(cell: Element, titles: string[], panels: string[]) {
  let after: Node | null = null;
  panels.forEach((panel, i) => {
    const content = textHosts(cell, panel);
    expect(content).toHaveLength(1);
    const heads = textHosts(cell, titles[i]).filter(
      (h) => before(h, content[0]) && (after === null || before(after, h)),
    );
    expect(heads.length).toBeGreaterThan(0);
    after = content[0];
  });
}

test("html_widgets_use_the_frame", async () => {
  const { articles } = await mount(
    notebook([
      code([
        widget(node("HTML", { html: '<b id="fake-html-w">fake html widget</b>' })),
        widget(node("HTMLMath", { html: '<span id="fake-math-w">fake math widget</span>' })),
      ]),
    ]),
  );
  const cell = articles[0];
  const frames = [...cell.querySelectorAll("iframe")];
  expect(frames).toHaveLength(2);
  const ids = ["fake-html-w", "fake-math-w"];
  frames.forEach((frame, i) => {
    expect(frame.getAttribute("sandbox")).toBe("");
    expect(frame.hasAttribute("src")).toBe(false);
    const srcdoc = frame.getAttribute("srcdoc") ?? "";
    expect(srcdoc).toContain(`id="${ids[i]}"`);
    const head = new DOMParser().parseFromString(srcdoc, "text/html").head.firstElementChild;
    expect(head?.tagName).toBe("META");
    expect(head?.getAttribute("http-equiv")).toBe("Content-Security-Policy");
    expect(head?.getAttribute("content")).toBe(FRAME_CSP);
    expect(document.getElementById(ids[i])).toBeNull();
  });
  expect(screen.queryByText("fake html widget")).toBeNull();
  expect(screen.queryByText("fake math widget")).toBeNull();
});

test("widget_values_are_text", async () => {
  const { articles } = await mount(
    notebook([
      code([
        widget(node("Label", { value: "<b>fake-x</b>" })),
        widget(node("Text", { label: "<i>fake-label</i>", value: "<u>fake-v</u>" })),
      ]),
    ]),
  );
  const cell = articles[0];
  expect(await within(cell).findByText("<b>fake-x</b>")).toBeInTheDocument();
  const field = await group(cell, "<i>fake-label</i>");
  expect(shows(field, "<i>fake-label</i>")).toBe(true);
  expect(showsValue(field, "<u>fake-v</u>")).toBe(true);
  expect(cell.querySelector("b, i, u")).toBeNull();
});

test("missing_widgets_say_why", async () => {
  const { articles } = await mount(
    notebook([
      code([
        widget(node("FakeCustomWidget", { shown: false })),
        { kind: "widget", widget: null, reason: "no saved state" },
      ]),
    ]),
  );
  const cell = articles[0];
  expect(await within(cell).findByText("Widget not shown: FakeCustomWidget")).toBeInTheDocument();
  expect(within(cell).getByText("Widget not shown: no saved state")).toBeInTheDocument();
});

test("saved_state_note_once_a_cell", async () => {
  const { articles } = await mount(
    notebook([
      code([
        text("fake before the widgets\n"),
        widget(node("IntSlider", { label: "Fake first", value: 1, min: 0, max: 3 })),
        widget(node("Checkbox", { label: "Fake second", value: false })),
      ]),
      code([widget(node("Button", { label: "Fake third" }))]),
      code([text("fake no widgets\n")]),
    ]),
  );
  const first = await group(articles[0], "Fake first");
  await group(articles[0], "Fake second");
  await group(articles[1], "Fake third");
  const notes = within(articles[0]).getAllByText(NOTE);
  expect(notes).toHaveLength(1);
  expect(before(notes[0], first)).toBe(true);
  expect(within(articles[1]).getAllByText(NOTE)).toHaveLength(1);
  expect(within(articles[2]).queryByText(NOTE)).toBeNull();
});
