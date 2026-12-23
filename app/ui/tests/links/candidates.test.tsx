import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { LinkRoot } from "../../src/chat/FileLink";
import { cachedPath, findPathCandidates, parsePathRef, resolveCached } from "../../src/chat/links";
import { MarkdownText } from "../../src/MarkdownText";

vi.mock("../../src/api", () => ({
  resolvePath: vi.fn(),
  openPath: vi.fn(),
  revealPath: vi.fn(),
}));

afterEach(cleanup);

const resolveMock = () => vi.mocked(api.resolvePath);

test("candidates_skip_urls_emails_and_prose", () => {
  const found = findPathCandidates(
    "Open http://x.org/a.txt, file:///etc/hosts, mailto:a@b.io, www.site.com/x and me@corp.com " +
      "or \\\\server\\share\\x.txt; also 3.14 and plain words.",
  );
  expect(found).toEqual([]);
});

test("candidates_strip_punctuation_and_keep_lines", () => {
  const found = findPathCandidates(
    "See (src/a.ts), src/b.ts: and src/c.ts:12. Then `lib/d.rs` or C:\\work\\e.txt!",
  );
  expect(found).toEqual(["src/a.ts", "src/b.ts", "src/c.ts:12", "lib/d.rs", "C:\\work\\e.txt"]);
});

test("bare_file_names_with_a_line_are_candidates", () => {
  const found = findPathCandidates("See README.md:12, main.rs:40:3 and Cargo.toml: now.");
  expect(found).toEqual(["README.md:12", "main.rs:40:3", "Cargo.toml"]);
  expect(parsePathRef(found[1])).toEqual({ path: "main.rs", line: 40 });
  expect(findPathCandidates("mailto:a.b javascript:x.y data:text.html localhost:8080")).toEqual([]);
});

test("misses_expire_and_fresh_skips_them", async () => {
  resolveMock()
    .mockReset()
    .mockImplementation(() => Promise.resolve(null));
  const cwd = "/q/expire";
  expect(await resolveCached(cwd, "a.txt")).toBeNull();
  expect(await resolveCached(cwd, "a.txt")).toBeNull();
  expect(resolveMock()).toHaveBeenCalledTimes(1);
  resolveMock().mockImplementation(() => Promise.resolve("/q/expire/a.txt"));
  expect(await resolveCached(cwd, "a.txt", true)).toBe("/q/expire/a.txt");
  expect(cachedPath(cwd, "a.txt")).toBe("/q/expire/a.txt");

  resolveMock().mockImplementation(() => Promise.resolve(null));
  expect(await resolveCached(cwd, "b.txt")).toBeNull();
  const now = Date.now();
  const clock = vi.spyOn(Date, "now").mockReturnValue(now + 60_000);
  expect(cachedPath(cwd, "b.txt")).toBeUndefined();
  clock.mockRestore();
});

test("resolves_are_cached_deduplicated_and_throttled", async () => {
  const waiting: ((v: string | null) => void)[] = [];
  resolveMock()
    .mockReset()
    .mockImplementation(() => new Promise((done) => waiting.push(done)));
  const cwd = "/q/throttle";
  const all = Array.from({ length: 10 }, (_, i) => resolveCached(cwd, `f${i}.txt`));
  resolveCached(cwd, "f0.txt");
  await act(async () => {});
  expect(resolveMock()).toHaveBeenCalledTimes(4);
  while (waiting.length > 0) {
    await act(async () => {
      for (const done of waiting.splice(0)) done(null);
    });
  }
  await Promise.all(all);
  expect(resolveMock()).toHaveBeenCalledTimes(10);
  expect(cachedPath(cwd, "f3.txt")).toBeNull();
  await resolveCached(cwd, "f3.txt");
  expect(resolveMock()).toHaveBeenCalledTimes(10);
});

function renderMarkdown(cwd: string, text: string, links = true) {
  render(
    <LinkRoot.Provider value={cwd}>
      <MarkdownText text={text} links={links} />
    </LinkRoot.Provider>,
  );
}

test("markdown_caps_candidates_and_skips_code_blocks", async () => {
  resolveMock()
    .mockReset()
    .mockImplementation(() => Promise.resolve(null));
  const many = Array.from({ length: 120 }, (_, i) => `d/f${i}.txt`).join(" ");
  renderMarkdown("/q/cap", `${many}\n\n\`\`\`\nblock/x.txt\n\`\`\``);
  await waitFor(() => expect(resolveMock()).toHaveBeenCalledTimes(50));
  await act(async () => {});
  expect(resolveMock()).toHaveBeenCalledTimes(50);
  expect(resolveMock()).not.toHaveBeenCalledWith("/q/cap", "block/x.txt");
});

test("streaming_text_is_not_resolved", async () => {
  resolveMock().mockReset();
  renderMarkdown("/q/stream", "half of src/ma", false);
  await act(async () => {});
  expect(resolveMock()).not.toHaveBeenCalled();
});

test("link_opens_from_the_keyboard_and_markdown_stays_inert", async () => {
  resolveMock()
    .mockReset()
    .mockImplementation((cwd: string, path: string) => Promise.resolve(`${cwd}/${path}`));
  vi.mocked(api.openPath).mockReset().mockResolvedValue(undefined);
  renderMarkdown("/q/keys", 'Read notes/a.md <a href="notes/a.md">raw</a> [x](notes/a.md)');
  const link = await screen.findByRole("link", { name: "notes/a.md" });
  fireEvent.keyDown(link, { key: "Enter" });
  expect(api.openPath).toHaveBeenCalledWith("/q/keys/notes/a.md");
  expect(link.getAttribute("href")).toBeNull();
  expect(document.querySelector("a")).toBeNull();
  expect(screen.getAllByRole("link")).toHaveLength(1);
});
