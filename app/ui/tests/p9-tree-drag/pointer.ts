import { act, fireEvent, screen } from "@testing-library/react";
import { vi } from "vitest";

// The test DOM has no pointer events, so they are mouse events with a pointer id.
export class FakePointerEvent extends MouseEvent {
  pointerId: number;
  pointerType: string;
  isPrimary: boolean;
  constructor(type: string, init: PointerEventInit = {}) {
    super(type, init);
    this.pointerId = init.pointerId ?? 1;
    this.pointerType = init.pointerType ?? "mouse";
    this.isPrimary = init.isPrimary ?? true;
  }
}

export const capture = vi.fn<(this: Element, pointerId: number) => void>();
export const release = vi.fn<(this: Element, pointerId: number) => void>();

type Hit = (x: number, y: number) => Element | null;
let hit: Hit = () => document.body;

export function installPointer(at: Hit) {
  hit = at;
  capture.mockReset();
  release.mockReset();
  vi.stubGlobal("PointerEvent", FakePointerEvent);
  Object.assign(Element.prototype, {
    setPointerCapture: capture,
    releasePointerCapture: release,
    hasPointerCapture: () => true,
  });
  Object.assign(document, { elementFromPoint: (x: number, y: number) => hit(x, y) });
}

export function removePointer() {
  vi.unstubAllGlobals();
  const proto = Element.prototype as unknown as Record<string, unknown>;
  delete proto.setPointerCapture;
  delete proto.releasePointerCapture;
  delete proto.hasPointerCapture;
  delete (document as unknown as Record<string, unknown>).elementFromPoint;
}

type At = { x: number; y: number; shift?: boolean };

function pointer(el: Element, type: string, at: At, buttons: number) {
  const event = new FakePointerEvent(type, {
    bubbles: true,
    cancelable: true,
    composed: true,
    button: 0,
    buttons,
    clientX: at.x,
    clientY: at.y,
    shiftKey: at.shift ?? false,
    pointerId: 1,
  });
  act(() => {
    el.dispatchEvent(event);
  });
}

export const pointerDown = (el: Element, at: At) => pointer(el, "pointerdown", at, 1);
export const pointerMove = (el: Element, at: At) => pointer(el, "pointermove", at, 1);
export const pointerUp = (el: Element, at: At) => pointer(el, "pointerup", at, 0);

export function shift(el: Element, held: boolean) {
  act(() => {
    if (held) fireEvent.keyDown(el, { key: "Shift", code: "ShiftLeft", shiftKey: true });
    else fireEvent.keyUp(el, { key: "Shift", code: "ShiftLeft", shiftKey: false });
  });
}

export function pressEscape(el: Element) {
  act(() => {
    fireEvent.keyDown(el, { key: "Escape", code: "Escape" });
  });
}

// The label that follows the pointer names the row it drags.
export const dragLabel = (name: string): HTMLElement | null =>
  screen.queryAllByRole("status").find((el) => el.textContent?.includes(name)) ?? null;
