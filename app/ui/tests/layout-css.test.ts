import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";

const css = readFileSync(join(__dirname, "../src/App.css"), "utf8");

function rule(selector: string): Record<string, string> {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const m = css.match(new RegExp(`(?:^|\\n)${escaped} \\{([^}]*)\\}`));
  if (!m) throw new Error(`no rule for ${selector}`);
  return Object.fromEntries(
    m[1]
      .split(";")
      .map((d) => d.split(":").map((x) => x.trim()))
      .filter((d) => d.length === 2 && d[0]),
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
