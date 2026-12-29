// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

// Vitest turns imported CSS into an empty module, so the file is read as text.
// App.css and the files its rules moved to.
const css: string = [
  "workspace/panes.css",
  "App.css",
  "ui/diff.css",
  "chat/composer-extras.css",
  "chat/tool-card.css",
]
  .map((f) => readFileSync(fileURLToPath(new URL(`../src/${f}`, import.meta.url)), "utf8"))
  .join("\n");

function rule(selector: string): Record<string, string> {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const m = css.match(new RegExp(`(?:^|\\n)${escaped} \\{([^}]*)\\}`));
  if (!m) throw new Error(`no rule for ${selector}`);
  return Object.fromEntries(
    m[1]
      .split(";")
      .map((d: string) => d.split(":").map((x: string) => x.trim()))
      .filter((d: string[]) => d.length === 2 && d[0]),
  );
}

test("chat_column_bounds_the_message_list_and_pins_the_composer", () => {
  expect(rule(".panel")).toMatchObject({ flex: "1", "min-height": "0", display: "flex" });
  expect(rule(".chat-view")).toMatchObject({
    display: "flex",
    "flex-direction": "column",
    flex: "1",
    "min-height": "0",
  });
  expect(rule(".message-list")).toMatchObject({ flex: "1", "min-height": "0" });
  expect(rule(".message-list > *")).toMatchObject({ flex: "1", "min-height": "0" });
  expect(rule(".composer")).toMatchObject({ flex: "none" });
  expect(rule(".tablist")).toMatchObject({ flex: "none" });
});

test("diffs_cards_dots_and_alerts_are_styled", () => {
  expect(rule(".diff-add").background).toBeTruthy();
  expect(rule(".diff-del").background).toBeTruthy();
  expect(rule(".diff-line")["white-space"]).toBe("pre");
  expect(rule(".card").border).toBeTruthy();
  expect(rule(".status-dot")["border-radius"]).toBe("50%");
  expect(rule('[role="alert"]').background).toBeTruthy();
});

test("styles_stay_local_and_follow_the_system_theme", () => {
  expect(css).not.toMatch(/@import|url\(|@font-face/);
  expect(rule(":root")["color-scheme"]).toBe("light dark");
});

test("composer_controls_stay_on_one_row", () => {
  expect(rule(".composer-toolbar")["flex-wrap"]).toBe("nowrap");
  expect(rule(".mode-pill")["white-space"]).toBe("nowrap");
  expect(rule(".composer-send")).toMatchObject({ flex: "none" });
  expect(rule(".composer-send")["margin-left"]).toBeUndefined();
  expect(rule(".mode-list")).toMatchObject({ width: "max-content" });
  expect(rule(".mode-list")["max-width"]).toContain("100cqw");
});

test("live_rows_truncate_the_title_before_the_remove_button", () => {
  expect(rule(".live-row")).toMatchObject({ flex: "1", "min-width": "0" });
  expect(rule(".live-item > .icon-button")).toMatchObject({ flex: "none" });
  expect(rule(".live-title")).toMatchObject({ "min-width": "0", "text-overflow": "ellipsis" });
});
