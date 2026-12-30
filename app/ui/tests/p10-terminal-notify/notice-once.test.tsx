import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import type { Attention } from "../../src/workspace/attention";
import NoticeSlot from "../../src/workspace/toast/NoticeSlot";
import type { ShownAsk } from "../../src/workspace/toast/signal";
import { installMatchMedia } from "../theme/harness";

const ask = (seq: number, title: string, state: Attention, sessionKey = `fake-key-${seq}`) =>
  ({ sessionKey, title, state, seq }) satisfies ShownAsk;

const line = (title: string) =>
  Array.from(document.querySelectorAll(".notice-text")).find((p) =>
    (p.textContent ?? "").startsWith(title),
  )?.textContent;

beforeEach(() => installMatchMedia(false));
afterEach(() => cleanup());

test("a_terminal_notice_says_its_state_once", async () => {
  render(
    <NoticeSlot
      asks={[
        ask(1, "Terminal: Fake deploy needs you", "needsYou", "pty:fake-1"),
        ask(2, "Terminal: Fake build finished", "finished", "pty:fake-2"),
        ask(3, "An agent in another terminal needs you", "needsYou", ""),
      ]}
      onShow={() => {}}
    />,
  );
  await screen.findByRole("button", { name: "Dismiss Terminal: Fake deploy needs you" });
  expect(line("Terminal: Fake deploy")).toBe("Terminal: Fake deploy needs you");
  expect(line("Terminal: Fake build")).toBe("Terminal: Fake build finished");
  expect(line("An agent in another terminal")).toBe("An agent in another terminal needs you");
});

test("a_plain_notice_keeps_its_state_word", async () => {
  render(
    <NoticeSlot
      asks={[ask(1, "Fake alpha", "needsYou"), ask(2, "Fake bravo", "finished")]}
      onShow={() => {}}
    />,
  );
  await screen.findByRole("button", { name: "Dismiss Fake alpha" });
  expect(line("Fake alpha")).toBe("Fake alpha needs your input");
  expect(line("Fake bravo")).toBe("Fake bravo finished");
});
