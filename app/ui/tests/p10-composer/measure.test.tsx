import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { createChatStore } from "../../src/chat/sessionStore";
import { resetApi } from "../workspace/helpers";
import { installLayout, models, observed, resizeTo, restoreLayout, size } from "./helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const TEXT = "fake line one\nfake line two";

let store: ReturnType<typeof createChatStore>;

const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
const height = () => box().style.height;

const mount = () => {
  store = createChatStore();
  render(<ChatView sessionKey="k1" title="Fake chat" cwd="/tmp/project" store={store} />);
  act(() => {
    store.dispatch("k1", models() as never);
  });
};

// The height a visible box of this width gets when the text is typed into it, as today.
const typedAt = (width: number) => {
  size.width = width;
  mount();
  fireEvent.change(box(), { target: { value: TEXT } });
  const h = height();
  cleanup();
  return h;
};

const px = (h: string) => Number.parseFloat(h);

beforeEach(() => {
  localStorage.clear();
  resetApi();
  installLayout(400);
});

afterEach(() => {
  cleanup();
  restoreLayout();
  localStorage.clear();
});

test("a_hidden_box_is_measured_when_shown", () => {
  const wide = typedAt(400);
  expect(px(wide), "a visible box is measured").toBeGreaterThan(0);

  size.width = 400;
  mount();
  const composer = box().closest(".composer") as HTMLElement;
  expect(
    observed().some((t) => t === box() || (composer.contains(t) && t.contains(box()))),
    "a resize observer watches the box",
  ).toBe(true);
  const empty = height();

  resizeTo(0);
  expect(height(), "a box of width 0 is skipped").toBe(empty);
  fireEvent.change(box(), { target: { value: TEXT } });
  expect(height(), "a hidden box is not measured").not.toBe("0px");
  resizeTo(0);
  expect(height()).not.toBe("0px");

  resizeTo(400);
  expect(height(), "measured once shown").toBe(wide);
});

test("a_width_change_measures_again", () => {
  const wide = typedAt(400);
  const narrow = typedAt(250);
  expect(px(narrow), "the fake wraps more when narrow").toBeGreaterThan(px(wide));

  size.width = 400;
  mount();
  fireEvent.change(box(), { target: { value: TEXT } });
  expect(height()).toBe(wide);

  resizeTo(250);
  expect(height(), "narrower: measured again").toBe(narrow);
  resizeTo(400);
  expect(height(), "wider: measured again").toBe(wide);
});
