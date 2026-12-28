import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import NoticeSlot from "../../src/workspace/toast/NoticeSlot";
import type { ShownAsk } from "../../src/workspace/toast/signal";
import { installMatchMedia } from "../theme/harness";

const ask = (seq: number, title: string): ShownAsk => ({
  sessionKey: `fake-key-${seq}`,
  title,
  state: "finished",
  seq,
});

beforeEach(() => installMatchMedia(false));
afterEach(cleanup);

test("notice_buttons_name_their_session", () => {
  render(<NoticeSlot asks={[ask(1, "Fake alpha"), ask(2, "Fake bravo")]} onShow={() => {}} />);
  expect(screen.getByRole("button", { name: "Show Fake alpha" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Dismiss Fake bravo" })).toBeInTheDocument();
});

test("dismiss_by_keyboard_moves_focus_to_the_next_notice", () => {
  render(<NoticeSlot asks={[ask(1, "Fake alpha"), ask(2, "Fake bravo")]} onShow={() => {}} />);
  const dismiss = screen.getByRole("button", { name: "Dismiss Fake alpha" });
  dismiss.focus();
  fireEvent.click(dismiss);
  expect(screen.queryByText("Fake alpha")).toBeNull();
  expect(screen.getByRole("button", { name: "Show Fake bravo" })).toHaveFocus();
});

test("dismissing_the_last_notice_gives_focus_back", () => {
  const outside = document.createElement("button");
  outside.textContent = "Fake outside";
  document.body.append(outside);
  try {
    render(<NoticeSlot asks={[ask(1, "Fake alpha")]} onShow={() => {}} />);
    outside.focus();
    const dismiss = screen.getByRole("button", { name: "Dismiss Fake alpha" });
    fireEvent.focus(dismiss, { relatedTarget: outside });
    dismiss.focus();
    fireEvent.click(dismiss);
    expect(outside).toHaveFocus();
  } finally {
    outside.remove();
  }
});

test("show_leaves_focus_where_the_session_put_it", () => {
  const target = document.createElement("button");
  document.body.append(target);
  try {
    render(
      <NoticeSlot
        asks={[ask(1, "Fake alpha"), ask(2, "Fake bravo")]}
        onShow={() => target.focus()}
      />,
    );
    const show = screen.getByRole("button", { name: "Show Fake alpha" });
    show.focus();
    fireEvent.click(show);
    expect(target).toHaveFocus();
  } finally {
    target.remove();
  }
});
