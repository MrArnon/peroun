import { expect, test } from "vitest";
import type { FileMatch } from "../../src/api";
import { insertMention, mentionAt, mentionText } from "../../src/chat/mentions/mentionToken";

const file = (path: string): FileMatch => ({ path, kind: "file" });
const folder = (path: string): FileMatch => ({ path, kind: "folder" });

test("token_at_start_or_after_space", () => {
  expect(mentionAt("@sr", 3)).toEqual({ start: 0, end: 3, query: "sr" });
  expect(mentionAt("see @a", 6)).toEqual({ start: 4, end: 6, query: "a" });
  expect(mentionAt("mail a@b", 8)).toBeNull();
  expect(mentionAt("@a b", 4)).toBeNull();
  expect(mentionAt("@a@b", 4)).toBeNull();
});

test("mention_text", () => {
  expect(mentionText(file("src/a.ts"))).toBe("@src/a.ts");
  expect(mentionText(folder("src"))).toBe("@src/");
  expect(mentionText(file("dir with space/g.txt"))).toBe('@"dir with space/g.txt"');
});

test("insert_replaces_the_token", () => {
  const inside = insertMention(
    "see @sr please",
    { start: 4, end: 7, query: "sr" },
    file("src/alpha.ts"),
  );
  expect(inside.text).toBe("see @src/alpha.ts please");
  expect(inside.caret).toBe("see @src/alpha.ts ".length);

  const alone = insertMention("@sr", { start: 0, end: 3, query: "sr" }, file("src/alpha.ts"));
  expect(alone.text).toBe("@src/alpha.ts ");
  expect(alone.caret).toBe("@src/alpha.ts ".length);
});
