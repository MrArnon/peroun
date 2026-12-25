// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string): string =>
  readFileSync(new URL(`../../src/${path}`, import.meta.url), "utf8").replace(
    /\/\*[\s\S]*?\*\//g,
    "",
  );

const rule = (css: string, selector: string): string => {
  const bodies = [...css.matchAll(/([^{};]+)\{([^{}]*)\}/g)]
    .filter(([, selectors]) => selectors.split(",").some((s) => s.trim() === selector))
    .map(([, , body]) => body);
  expect(bodies.length, selector).toBeGreaterThan(0);
  return bodies.join(";");
};

const declares = (css: string, selector: string, property: string, value: string) =>
  expect(rule(css, selector), `${selector} ${property}`).toMatch(
    new RegExp(`(^|[;\\s])${property}\\s*:\\s*${value.replace(/[.()]/g, "\\$&")}\\s*(;|$)`),
  );

test("a_task_description_keeps_room_for_its_words_and_wraps_the_meta_line_instead", () => {
  declares(read("chat/tasks/tasks.css"), ".task-desc", "flex", "1 1 16ch");
});

test("the_mention_list_scrolls_its_options_and_keeps_the_more_line_in_view", () => {
  const css = read("chat/composer-extras.css");
  declares(css, ".mention-list", "display", "flex");
  declares(css, ".mention-list", "flex-direction", "column");
  declares(css, ".mention-list", "overflow", "hidden");
  declares(css, '.mention-list [role="listbox"]', "overflow-y", "auto");
  declares(css, '.mention-list [role="listbox"]', "min-height", "0");
  declares(css, ".mention-list > p", "flex", "none");
});

test("queue_tasks_and_changes_buttons_share_the_toolbar_button_look", () => {
  const css = read("App.css");
  for (const selector of [
    ".queue button",
    ".tasks-strip",
    ".tasks-panel button",
    ".changes-header button",
    ".changes-diff-header button",
  ]) {
    declares(css, selector, "border", "1px solid var(--border-strong)");
    declares(css, selector, "background", "var(--surface-1-bg)");
  }
  declares(css, ".queue button:disabled", "color", "var(--disabled-fg)");
});

test("a_queued_row_wraps_its_buttons_before_the_text_box_gets_too_narrow", () => {
  const css = read("chat/chat-extras.css");
  declares(css, ".queue li", "flex-wrap", "wrap");
  declares(css, ".queue input", "flex", "1 1 16ch");
});

test("the_terminal_shows_the_pane_background_around_its_rows", () => {
  declares(read("App.css"), ".terminal .xterm .xterm-viewport", "background-color", "transparent");
});
