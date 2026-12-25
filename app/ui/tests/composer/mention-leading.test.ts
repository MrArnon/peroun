import { expect, test } from "vitest";
import { mentionText } from "../../src/chat/mentions/mentionToken";

test("paths_the_agent_would_read_as_home_or_options_get_a_dot_slash", () => {
  expect(mentionText({ path: "~", kind: "folder" })).toBe("@./~/");
  expect(mentionText({ path: "~fake.txt", kind: "file" })).toBe("@./~fake.txt");
  expect(mentionText({ path: "@fake/notes.md", kind: "file" })).toBe("@./@fake/notes.md");
  expect(mentionText({ path: "-fake-flag.txt", kind: "file" })).toBe("@./-fake-flag.txt");
  expect(mentionText({ path: "~ fake dir", kind: "folder" })).toBe('@"./~ fake dir/"');
  expect(mentionText({ path: "src/~fake.ts", kind: "file" })).toBe("@src/~fake.ts");
  expect(mentionText({ path: "src/alpha.ts", kind: "file" })).toBe("@src/alpha.ts");
});
