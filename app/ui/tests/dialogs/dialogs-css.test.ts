// @vitest-environment node
// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css: string = readFileSync(new URL("../../src/App.css", import.meta.url), "utf8");

const body = (selector: string): string => {
  const at = css.indexOf(`${selector} {`);
  expect(at, selector).toBeGreaterThanOrEqual(0);
  return css.slice(at, css.indexOf("}", at));
};

test("danger_dialog_button_uses_danger_tokens", () => {
  const rule = body('.dialog-button[data-variant="danger"]');
  expect(rule).toMatch(/background:\s*var\(--danger-bg\)/);
  expect(rule).toMatch(/color:\s*var\(--danger-fg\)/);
});

test("single_pane_has_no_focus_accent", () => {
  expect(body('.panes[data-count="1"] .pane-focused')).toMatch(/box-shadow:\s*none/);
  expect(body('.panes[data-count="1"] .pane-focused > .pane-bar')).toMatch(
    /border-top-color:\s*transparent/,
  );
});

test("narrow_chat_header_drops_path_then_profile_then_mode", () => {
  const widths = (selector: string) =>
    [...css.matchAll(/@container \(max-width: (\d+)px\) \{\s*([^{]+)\{/g)]
      .filter((m) => m[2].trim() === selector)
      .map((m) => Number(m[1]));
  const [repo] = widths(".chat-repo");
  const [profile] = widths(".chat-profile");
  const [mode] = widths(".chat-header select");
  expect(repo).toBeGreaterThan(profile);
  expect(profile).toBeGreaterThan(mode);
  expect(body(".chat-title")).toMatch(/flex:\s*none/);
});
