import { cleanup, render } from "@testing-library/react";
import { useRef } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { MenuLayer } from "../../../src/extensions/parts/MenuLayer";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function Probe({ watch }: { watch: unknown }) {
  const button = useRef<HTMLButtonElement>(null);
  const layer = useRef<HTMLDivElement>(null);
  return (
    <>
      <button ref={button} type="button">
        open
      </button>
      <MenuLayer open button={button} layer={layer} onAway={() => {}} watch={watch}>
        <div role="menu" aria-label="probe" />
      </MenuLayer>
    </>
  );
}

test("menu_layer_is_placed_again_when_watch_changes", () => {
  vi.spyOn(document.documentElement, "clientWidth", "get").mockReturnValue(1000);
  const height = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(100);
  const bottom = window.innerHeight - 16;
  vi.spyOn(HTMLButtonElement.prototype, "getBoundingClientRect").mockReturnValue({
    top: bottom - 24,
    bottom,
    right: 600,
    left: 520,
    width: 80,
    height: 24,
  } as DOMRect);
  const view = render(<Probe watch={false} />);
  const layer = () => document.querySelector(".ext-menu-layer") as HTMLElement;
  expect(layer().style.top).toBe(`${bottom - 24 - 100}px`);
  height.mockReturnValue(140);
  view.rerender(<Probe watch={true} />);
  expect(layer().style.top).toBe(`${bottom - 24 - 140}px`);
});
