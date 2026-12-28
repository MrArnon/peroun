import { render, screen, within } from "@testing-library/react";
import { useRef } from "react";
import { vi } from "vitest";
import type { FolderEntry } from "../../src/api";
import { useTreeDrop } from "../../src/chat/treeDrop";
import ExplorerPanel from "../../src/explorer/ExplorerPanel";
import { TREE_DRAG_START_PX } from "../../src/releaseLimits";
import { findItem, props, ROOT, serve, settle } from "../explorer/helpers";
import { installPointer, pointerDown, pointerMove, pointerUp, shift } from "./pointer";

export const PANE_ID = 2;
export const TREE_AT = { x: 20, y: 20 };
export const BOX_AT = { x: 250, y: 50 };
export const PANE_AT = { x: 450, y: 50 };
export const ELSEWHERE_AT = { x: 650, y: 50 };

const entry = (name: string, kind: "file" | "folder"): FolderEntry =>
  ({ name, kind, inside: true, repo: false }) as FolderEntry;

type BoxTarget = Parameters<typeof useTreeDrop>[1];

function Box(p: { target: BoxTarget }) {
  const ref = useRef<HTMLTextAreaElement>(null);
  useTreeDrop(ref, p.target);
  return <textarea ref={ref} aria-label="Fake message box" />;
}

export function mountScene(cwd: string = ROOT) {
  serve({
    "": [entry("src", "folder"), entry("README.md", "file")],
    src: [entry("app.ts", "file"), entry("my notes.md", "file")],
  });
  const target = { sessionKey: "fake-session", cwd, onAttach: vi.fn(), onInsert: vi.fn() };
  const p = props();
  render(
    <>
      <ExplorerPanel {...p} />
      <Box target={target} />
      <section className="pane" data-pane-id={PANE_ID} aria-label="Fake pane">
        <div data-fake-pane-body="">Fake pane body</div>
        <iframe title="Fake frame one" style={{ pointerEvents: "auto" }} />
        <iframe title="Fake frame two" />
      </section>
    </>,
  );
  const box = () => screen.getByRole("textbox", { name: "Fake message box" });
  const paneBody = () => document.querySelector("[data-fake-pane-body]") as HTMLElement;
  let pressed: Element = document.body;
  installPointer((x) => {
    if (x < 100) return pressed;
    if (x >= 200 && x < 300) return box();
    if (x >= 400 && x < 500) return paneBody();
    return document.body;
  });
  // The press goes to the row's own text, so it reaches a handler on any of its ancestors.
  const row = async (label: string) => {
    const el = within(await findItem(label)).getAllByText(label)[0];
    pressed = el;
    return el;
  };
  return { target, openFile: p.openFile, row, box, paneBody };
}

export async function loadChunk() {
  await import("../../src/workspace/treeDrag/treeDrag");
  await settle();
}

export async function press(el: Element) {
  pointerDown(el, TREE_AT);
  await loadChunk();
}

// Presses the row, moves past the start distance, then over the target.
export async function dragTo(el: Element, at: { x: number; y: number }, held = false) {
  await press(el);
  pointerMove(el, { x: TREE_AT.x + TREE_DRAG_START_PX * 3, y: TREE_AT.y });
  if (held) shift(el, true);
  pointerMove(el, { ...at, shift: held });
  await settle();
}

export async function dropAt(el: Element, at: { x: number; y: number }, held = false) {
  await dragTo(el, at, held);
  pointerUp(el, { ...at, shift: held });
  await settle();
}
