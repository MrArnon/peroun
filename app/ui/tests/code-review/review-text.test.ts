import { expect, test } from "vitest";
import { mentionText } from "../../src/chat/mentions/mentionToken";
import { QUOTED_LINE_MAX, QUOTED_LINES_MAX } from "../../src/viewer/review/limits";
import { reviewText } from "../../src/viewer/review/reviewText";

type Comment = Parameters<typeof reviewText>[2][number];

const note = (over: Partial<Comment>): Comment => ({
  id: "fake-comment",
  side: "new",
  from: 1,
  to: 1,
  text: "fake note",
  quoted: ["fake line"],
  ...over,
});

test("review_text_has_its_shape", () => {
  const comments = [
    note({
      id: "fake-2",
      side: "old",
      from: 30,
      to: 30,
      text: "Why did this go?",
      quoted: ["validate(input);"],
    }),
    note({
      id: "fake-1",
      from: 12,
      to: 14,
      text: "Rename total to count.",
      quoted: ["const total = items.length;", "return total;"],
    }),
  ];
  expect(reviewText("/fake/repo/src/beta.ts", "/fake/repo", comments)).toBe(
    [
      "Review of src/beta.ts:",
      "",
      "@src/beta.ts#L12-14",
      "> const total = items.length;",
      "> return total;",
      "Rename total to count.",
      "",
      "@src/beta.ts#L30 (removed lines, as in the last commit)",
      "> validate(input);",
      "Why did this go?",
    ].join("\n"),
  );
});

test("mentions_are_written_as_the_message_box_writes_them", () => {
  const first = (path: string, cwd: string, c: Comment) =>
    reviewText(path, cwd, [c]).split("\n").slice(0, 3);

  expect(first("/fake/repo/src/a b.ts", "/fake/repo", note({ from: 12, to: 14 }))).toEqual([
    "Review of src/a b.ts:",
    "",
    '@"src/a b.ts"#L12-14',
  ]);
  expect(mentionText({ path: "src/a b.ts", kind: "file" })).toBe('@"src/a b.ts"');

  const dash = first("/fake/repo/-fake-flag.ts", "/fake/repo", note({ from: 3, to: 3 }));
  expect(dash[2]).toBe("@./-fake-flag.ts#L3");
  expect(dash[2]).toBe(`${mentionText({ path: "-fake-flag.ts", kind: "file" })}#L3`);

  const outside = first("/fake/elsewhere/notes.ts", "/fake/repo", note({ from: 2, to: 2 }));
  expect(outside).toEqual([
    "Review of /fake/elsewhere/notes.ts:",
    "",
    "@/fake/elsewhere/notes.ts#L2",
  ]);

  const sibling = first("/fake/repository/x.ts", "/fake/repo", note({ from: 5, to: 6 }));
  expect(sibling[2]).toBe("@/fake/repository/x.ts#L5-6");

  const removed = first(
    "/fake/repo/src/a b.ts",
    "/fake/repo",
    note({ side: "old", from: 7, to: 9 }),
  );
  expect(removed[2]).toBe('@"src/a b.ts"#L7-9 (removed lines, as in the last commit)');
});

test("quotes_are_capped", () => {
  expect(QUOTED_LINES_MAX).toBe(10);
  expect(QUOTED_LINE_MAX).toBe(500);
  const eleven = Array.from({ length: 11 }, (_, i) => `fake quoted ${i + 1}`);
  const lines = reviewText("/fake/repo/src/gamma.ts", "/fake/repo", [
    note({ from: 1, to: 11, text: "fake eleven", quoted: eleven }),
  ]).split("\n");
  expect(lines.slice(2)).toEqual([
    "@src/gamma.ts#L1-11",
    ...eleven.slice(0, 10).map((l) => `> ${l}`),
    "> …",
    "fake eleven",
  ]);

  const ten = reviewText("/fake/repo/src/gamma.ts", "/fake/repo", [
    note({ from: 1, to: 10, quoted: eleven.slice(0, 10) }),
  ]);
  expect(ten).not.toContain("> …");

  const long = `${"x".repeat(500)}y`;
  const exact = "z".repeat(500);
  const cut = reviewText("/fake/repo/src/gamma.ts", "/fake/repo", [
    note({ from: 4, to: 5, quoted: [long, exact] }),
  ]).split("\n");
  expect(cut.slice(3, 5)).toEqual([`> ${"x".repeat(500)}…`, `> ${exact}`]);
});
