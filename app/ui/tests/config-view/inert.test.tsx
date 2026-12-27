import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { resetApi } from "../workspace/helpers";
import { withItems } from "./files-fixture";
import { item, plain, row, settingsView } from "./fixtures";
import { configMocks, resetConfigApi } from "./mocks";
import { codeTexts, openTab, renderView, textOf, waitRead } from "./render";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () => (await import("./mocks")).createConfigApiMock());

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
});

afterEach(() => {
  cleanup();
});

const RLO = "\u202E";
const ESC = "\u001b";
const MARK = "<U+202E>";
const HTML = "<img src=x onerror=alert(1)>";

test("config_text_is_inert", async () => {
  const description = `${HTML}${ESC}[31mfake red${ESC}[0m ${RLO}gnp.fake`;
  const base = withItems([item("cfg-20", "user", "agent", `fake-${RLO}odd`, { description })]);
  configMocks.configOverview.mockResolvedValue({
    ...base,
    settings: [
      settingsView("user", "cfg-1", [row("fakeOddKey", "user", plain(`${HTML}${RLO}value`))]),
    ],
  });
  await renderView();
  await waitRead();

  const files = await openTab("Files");
  expect(document.querySelector("img")).toBeNull();
  const shown = textOf(files);
  expect(shown).not.toContain(RLO);
  expect(shown).toContain(HTML);
  expect(shown).toContain("[31mfake red");
  expect(shown).toContain(`${MARK}gnp.fake`);
  expect(codeTexts(files)).toContain(`fake-${MARK}odd`);
  const marks = Array.from(files.querySelectorAll("*")).filter(
    (el) => el.children.length === 0 && el.textContent === MARK,
  );
  expect(marks.length).toBeGreaterThanOrEqual(2);

  const settings = await openTab("Settings");
  expect(document.querySelector("img")).toBeNull();
  expect(textOf(settings)).toContain(`${HTML}${MARK}value`);
  expect(textOf(settings)).not.toContain(RLO);
});
