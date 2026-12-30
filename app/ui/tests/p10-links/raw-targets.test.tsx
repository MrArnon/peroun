import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { forgetPath, LinkRoot } from "../../src/chat/FileLink";
import { MarkdownText } from "../../src/MarkdownText";

vi.mock("../../src/api", () => ({
  resolvePath: vi.fn(),
  openPath: vi.fn(),
  revealPath: vi.fn(),
}));

afterEach(cleanup);

const resolveMock = () => vi.mocked(api.resolvePath);

const show = (cwd: string, text: string) =>
  render(
    <LinkRoot.Provider value={cwd}>
      <MarkdownText text={text} />
    </LinkRoot.Provider>,
  );

test("backslash_targets_reach_the_core_as_written", async () => {
  resolveMock()
    .mockReset()
    .mockImplementation((_cwd, path) =>
      Promise.resolve(path.startsWith("~") ? "/home/fake-user/work/today.md" : "C:\\work\\a.md"),
    );
  show("/q/raw", "See [Today](~\\work\\today.md) and [Drive](C:\\work\\a.md:3).");
  await waitFor(() => expect(screen.getByText("Today").closest("[title]")).not.toBeNull());
  const asked = resolveMock().mock.calls.map((c) => c[1]);
  expect(asked).toContain("~\\work\\today.md");
  expect(asked).toContain("C:\\work\\a.md");
  expect(asked.some((p) => p.includes("%5C"))).toBe(false);
  expect(screen.getByText("Today").closest("[title]")?.getAttribute("title")).toBe(
    "~\\work\\today.md",
  );
});

test("web_targets_stay_inert_with_raw_targets", async () => {
  resolveMock()
    .mockReset()
    .mockImplementation(() => Promise.resolve("/q/web/x"));
  show("/q/web", "[Site](https://example.invalid/a b) and [Bad](javascript:alert(1))");
  await act(async () => {});
  expect(resolveMock()).not.toHaveBeenCalled();
  expect(screen.getByText("Bad").getAttribute("title") ?? "").toBe("");
});

test("an_outside_target_is_asked_again_when_forgotten", async () => {
  const cwd = "/q/again";
  resolveMock()
    .mockReset()
    .mockImplementation(() => Promise.resolve(null));
  show(cwd, "Read [Notes](/elsewhere/fake-notes.md).");
  expect(await screen.findByText(/outside your folders/)).toBeTruthy();
  resolveMock().mockImplementation(() => Promise.resolve("/elsewhere/fake-notes.md"));
  act(() => forgetPath(cwd, "/elsewhere/fake-notes.md"));
  await waitFor(() => expect(screen.queryByText(/outside your folders/)).toBeNull());
  expect(resolveMock()).toHaveBeenCalledTimes(2);
});
