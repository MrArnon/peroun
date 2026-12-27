// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string): string => readFileSync(new URL(path, import.meta.url), "utf8");

test("the_initial_badge_stylesheet_holds_no_settings_rules", () => {
  const initial = read("../../src/agents/agents.css");
  expect(initial).toContain(".agent-badge");
  for (const selector of [".agent-list", ".agent-row", ".agent-description", ".listed-session"])
    expect(initial).not.toContain(selector);
  const lazy = read("../../src/agents/agent-settings.css");
  for (const selector of [".agent-list", ".agent-row", ".agent-description", ".listed-session"])
    expect(lazy).toContain(selector);
  for (const source of ["AgentSettings.tsx", "ListedSession.tsx"])
    expect(read(`../../src/agents/${source}`)).toContain('import "./agent-settings.css";');
});
