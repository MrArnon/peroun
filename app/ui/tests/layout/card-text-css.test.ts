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
  .map((f) => readFileSync(fileURLToPath(new URL(`../../src/${f}`, import.meta.url)), "utf8"))
  .join("\n")
  .replace(/\/\*[\s\S]*?\*\//g, "");

type Rule = { selector: string; body: string; nested: boolean };

function rules(): Rule[] {
  const out: Rule[] = [];
  const stack: boolean[] = [];
  let head = "";
  let i = 0;
  while (i < css.length) {
    const c = css[i];
    if (c === "{") {
      const selector = head.trim().replace(/\s+/g, " ");
      head = "";
      if (selector.startsWith("@")) {
        stack.push(true);
        i++;
        continue;
      }
      const end = css.indexOf("}", i);
      out.push({ selector, body: css.slice(i + 1, end), nested: stack.length > 0 });
      i = end + 1;
      continue;
    }
    if (c === "}") {
      stack.pop();
      head = "";
    } else {
      head += c;
    }
    i++;
  }
  return out;
}

// Rules whose whole selector is exactly the one named, not a list that includes it; later ones win.
function rule(selector: string): Record<string, string> {
  const all = rules().filter((r) => r.selector === selector);
  const top = all.filter((r) => !r.nested);
  const found = top.length > 0 ? top : all.slice(0, 1);
  if (found.length === 0) throw new Error(`no rule for ${selector}`);
  return Object.fromEntries(
    found
      .map((r) => r.body)
      .join(";")
      .split(";")
      .map((d: string) => {
        const at = d.indexOf(":");
        return at < 0 ? ["", ""] : [d.slice(0, at).trim(), d.slice(at + 1).trim()];
      })
      .filter((d: string[]) => d[0]),
  );
}

test("question_fieldset_can_shrink", () => {
  expect(rule(".question-group")["min-width"]).toBe("0");
});

test("option_description_sits_under_its_option", () => {
  const r = rule(".option-description");
  expect(r.display).toBe("block");
  expect(r["margin-left"]).toBeTruthy();
});

test("other_answer_field_fits", () => {
  expect(rule('.question-group input[type="text"]')).toMatchObject({
    "box-sizing": "border-box",
    width: "100%",
    "max-width": "100%",
  });
});

test("cards_wrap_long_words", () => {
  const r = rule(".card");
  expect(r).toMatchObject({ "min-width": "0", "overflow-wrap": "anywhere" });
  expect(r.border).toBeTruthy();
});

test("card_inputs_wrap_paths", () => {
  expect(rule(".card-input")).toMatchObject({
    "white-space": "pre-wrap",
    "overflow-wrap": "anywhere",
  });
});

test("markdown_blocks_scroll_inside_the_card", () => {
  expect(rule(".markdown pre")).toMatchObject({ "overflow-x": "auto", "max-width": "100%" });
  expect(rule(".markdown table")).toMatchObject({
    display: "block",
    "max-width": "100%",
    "overflow-x": "auto",
  });
  expect(rule(".markdown pre code")).toMatchObject({
    "white-space": "pre",
    "overflow-wrap": "normal",
  });
});

test("tool_details_and_bubbles_wrap", () => {
  for (const selector of [".tool-detail", ".msg-bubble"]) {
    expect(rule(selector)).toMatchObject({ "min-width": "0", "overflow-wrap": "anywhere" });
  }
  expect(rule(".tool-summary")).toMatchObject({
    "white-space": "nowrap",
    "text-overflow": "ellipsis",
  });
  expect(rule(".diff-line")["white-space"]).toBe("pre");
});
