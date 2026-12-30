import { act, screen } from "@testing-library/react";
import { listeners } from "../workspace/helpers";

export const UNFOLD = "Unfold all tool details";
export const FOLD = "Fold all tool details";

export const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 50)));

export function push(key: string, event: Record<string, unknown>) {
  act(() => {
    listeners.agentEvent?.({ sessionKey: key, event: event as { kind: string } });
  });
}

export const ask = (key: string, text: string) => push(key, { kind: "userPrompt", text });

export const say = (key: string, id: string, text: string) =>
  push(key, { kind: "assistantMessage", messageId: id, blocks: [{ type: "text", text }] });

export function run(key: string, word: string, done = true) {
  push(key, {
    kind: "assistantMessage",
    messageId: `m-fake-${word}`,
    blocks: [
      {
        type: "toolUse",
        id: `t-fake-${word}`,
        name: "Bash",
        input: { command: `echo fake-${word}`, description: `Fake ${word}` },
      },
    ],
  });
  if (done) finish(key, word);
}

export const finish = (key: string, word: string) =>
  push(key, {
    kind: "toolResult",
    toolUseId: `t-fake-${word}`,
    text: `FAKE-OUT-${word}`,
    isError: false,
  });

export function lookups(key: string, word: string) {
  const names = ["Read", "Grep", "Glob"];
  push(key, {
    kind: "assistantMessage",
    messageId: `m-fake-${word}`,
    blocks: names.map((name, i) => ({
      type: "toolUse",
      id: `t-fake-${word}-${i}`,
      name,
      input: { file_path: `/fake/work/fake-${word}-${i}.txt`, pattern: "fake-needle" },
    })),
  });
  names.forEach((_, i) => {
    push(key, {
      kind: "toolResult",
      toolUseId: `t-fake-${word}-${i}`,
      text: `FAKE-OUT-${word}-${i}`,
      isError: false,
    });
  });
}

export const turnEnd = (key: string) =>
  push(key, { kind: "turnEnd", isError: false, durationMs: 5 });

export const shows = (text: string) => screen.queryByText(new RegExp(text)) !== null;

const isTurnButton = (el: Element) => /tool details/.test(el.textContent ?? "");

// The row's own toggle: the innermost element carrying aria-expanded whose text names the row.
export function rowToggle(word: string): HTMLElement {
  const all = [...document.querySelectorAll<HTMLElement>("[aria-expanded]")].filter(
    (el) => !isTurnButton(el),
  );
  const named = all.filter((el) => (el.textContent ?? "").includes(word));
  const inner = named.find((el) => !named.some((other) => other !== el && el.contains(other)));
  if (inner) return inner;
  const near = all.find((el) => (el.parentElement?.textContent ?? "").includes(word));
  if (!near) throw new Error(`no toggle for the row ${word}`);
  return near;
}

export const isOpen = (word: string) => rowToggle(word).getAttribute("aria-expanded") === "true";

export const follows = (a: Node, b: Node) =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
