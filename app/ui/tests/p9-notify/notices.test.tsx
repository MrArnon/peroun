import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { JSX } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Attention } from "../../src/workspace/attention";
import type { ShownAsk } from "../../src/workspace/toast/signal";
import { installMatchMedia } from "../theme/harness";

type SlotProps = { asks: ShownAsk[]; onShow: (sessionKey: string) => void };

const WORDS: Record<Attention, string> = {
  needsYou: "needs your input",
  finished: "finished",
  failed: "failed",
};

const ask = (seq: number, title: string, state: Attention = "finished"): ShownAsk => ({
  sessionKey: `fake-key-${seq}`,
  title,
  state,
  seq,
});

const loadSlot = async () =>
  (await import("../../src/workspace/toast/NoticeSlot")).default as (
    props: SlotProps,
  ) => JSX.Element | null;

const showButtons = () => screen.queryAllByRole("button", { name: /^Show\b/ });

const present = (title: string) => (document.body.textContent ?? "").includes(title);

// The innermost element holding the title and a button: one notice.
const noticeOf = (title: string): HTMLElement => {
  const holders = Array.from(document.body.querySelectorAll<HTMLElement>("*")).filter(
    (el) => (el.textContent ?? "").includes(title) && el.querySelector("button") !== null,
  );
  const inner = holders.filter((el) => !holders.some((o) => o !== el && el.contains(o)));
  expect(inner, `one notice for ${title}`).toHaveLength(1);
  return inner[0];
};

const textWithoutButtons = (el: HTMLElement) => {
  const copy = el.cloneNode(true) as HTMLElement;
  for (const b of Array.from(copy.querySelectorAll("button"))) b.remove();
  return (copy.textContent ?? "").replace(/\s+/g, " ").trim();
};

const advance = (ms: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });

beforeEach(() => {
  vi.resetModules();
  installMatchMedia(false);
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("notices_carry_the_state_only", async () => {
  const NoticeSlot = await loadSlot();
  const asks = [
    ask(1, "Fake alpha", "needsYou"),
    ask(2, "Fake bravo", "finished"),
    ask(3, "Fake charlie", "failed"),
  ];
  render(<NoticeSlot asks={asks} onShow={() => {}} />);
  for (const a of asks) {
    const notice = noticeOf(a.title);
    expect(notice.closest('[role="status"]')).not.toBeNull();
    const text = textWithoutButtons(notice);
    expect(text).toContain(a.title);
    expect(text).toContain(WORDS[a.state]);
    const rest = text.replace(a.title, "").replace(WORDS[a.state], "");
    expect(rest).toMatch(/^[\s\p{P}]*$/u);
  }
});

test("notices_are_capped_and_expire", async () => {
  const NoticeSlot = await loadSlot();
  const onShow = vi.fn();
  const all = [
    ask(1, "Fake alpha"),
    ask(2, "Fake bravo"),
    ask(3, "Fake charlie"),
    ask(4, "Fake delta"),
  ];
  const view = render(<NoticeSlot asks={all.slice(0, 1)} onShow={onShow} />);
  view.rerender(<NoticeSlot asks={all.slice(0, 2)} onShow={onShow} />);
  view.rerender(<NoticeSlot asks={all.slice(0, 3)} onShow={onShow} />);
  expect(showButtons()).toHaveLength(3);
  view.rerender(<NoticeSlot asks={all.slice(1, 4)} onShow={onShow} />);
  expect(showButtons()).toHaveLength(3);
  expect(present("Fake alpha")).toBe(false);
  for (const title of ["Fake bravo", "Fake charlie", "Fake delta"]) {
    expect(present(title)).toBe(true);
  }
  view.unmount();

  vi.resetModules();
  const Timed = await loadSlot();
  const one = [ask(10, "Fake echo")];
  const timed = render(<Timed asks={one} onShow={onShow} />);
  await advance(7_999);
  expect(present("Fake echo")).toBe(true);
  await advance(1);
  expect(present("Fake echo")).toBe(false);
  timed.rerender(<Timed asks={[...one]} onShow={onShow} />);
  await advance(0);
  expect(present("Fake echo")).toBe(false);
  timed.unmount();

  vi.resetModules();
  const Hovered = await loadSlot();
  render(<Hovered asks={[ask(11, "Fake foxtrot")]} onShow={onShow} />);
  const target = within(noticeOf("Fake foxtrot")).getByRole("button", { name: /^Show\b/ });
  fireEvent.pointerEnter(target);
  fireEvent.mouseEnter(target);
  await advance(20_000);
  expect(present("Fake foxtrot")).toBe(true);
  fireEvent.pointerLeave(target);
  fireEvent.mouseLeave(target);
  await advance(8_000);
  expect(present("Fake foxtrot")).toBe(false);
  expect(onShow).not.toHaveBeenCalled();
});

test("show_focuses_the_session", async () => {
  const NoticeSlot = await loadSlot();
  const onShow = vi.fn();
  const asks = [ask(1, "Fake alpha", "needsYou")];
  const view = render(<NoticeSlot asks={asks} onShow={onShow} />);
  fireEvent.click(screen.getByRole("button", { name: /^Show\b/ }));
  expect(onShow).toHaveBeenCalledTimes(1);
  expect(onShow).toHaveBeenLastCalledWith("fake-key-1");
  expect(present("Fake alpha")).toBe(false);
  view.rerender(<NoticeSlot asks={[...asks]} onShow={onShow} />);
  await advance(0);
  expect(present("Fake alpha")).toBe(false);
  expect(onShow).toHaveBeenCalledTimes(1);
});
