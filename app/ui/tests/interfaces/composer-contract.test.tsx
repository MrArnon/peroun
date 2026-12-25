import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { Composer } from "../../src/chat/Composer";
import type { OutgoingMessage } from "../../src/chat/outgoing";

vi.mock("../../src/api");

type Props = ComponentProps<typeof Composer>;

function mount(extra: { running?: boolean; onSend?: (m: OutgoingMessage) => boolean | undefined }) {
  const onSend = vi.fn<(m: OutgoingMessage) => boolean | undefined>(
    extra.onSend ?? (() => undefined),
  );
  const onInterrupt = vi.fn();
  const props = {
    sessionKey: "s-1",
    cwd: "/fake/work",
    running: extra.running ?? false,
    onSend,
    onInterrupt,
  } as unknown as Props;
  render(<Composer {...props} />);
  const box = screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;
  return { box, onSend, onInterrupt };
}

function type(box: HTMLTextAreaElement, text: string) {
  fireEvent.change(box, { target: { value: text } });
}

afterEach(cleanup);

test("composer_sends_an_outgoing_message", () => {
  const { box, onSend } = mount({});
  type(box, "hi");
  fireEvent.keyDown(box, { key: "Enter" });
  expect(onSend).toHaveBeenCalledTimes(1);
  expect(onSend).toHaveBeenCalledWith({ text: "hi", attachments: [] });
  expect(box.value).toBe("");
});

test("composer_sends_while_running", () => {
  const { box, onSend, onInterrupt } = mount({ running: true });
  expect(screen.getByRole("button", { name: "Queue message" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Interrupt" })).toBeInTheDocument();

  type(box, "first");
  fireEvent.keyDown(box, { key: "Enter" });
  expect(onSend).toHaveBeenLastCalledWith({ text: "first", attachments: [] });

  type(box, "second");
  fireEvent.click(screen.getByRole("button", { name: "Queue message" }));
  expect(onSend).toHaveBeenLastCalledWith({ text: "second", attachments: [] });
  expect(onSend).toHaveBeenCalledTimes(2);
  expect(onInterrupt).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "Interrupt" }));
  expect(onInterrupt).toHaveBeenCalledTimes(1);
  expect(onSend).toHaveBeenCalledTimes(2);
});

test("send_button_is_named_send_when_idle", () => {
  mount({});
  expect(screen.getByRole("button", { name: "Send" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Queue message" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Interrupt" })).not.toBeInTheDocument();
});

test("refused_send_keeps_the_text", () => {
  const { box, onSend } = mount({ onSend: () => false });
  type(box, "hi");
  fireEvent.keyDown(box, { key: "Enter" });
  expect(onSend).toHaveBeenCalledWith({ text: "hi", attachments: [] });
  expect(box.value).toBe("hi");
});
