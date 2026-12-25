import { hasGrammar } from "./languages";

// A syntax class, or null for plain text.
export type Token = { text: string; type: string | null };

type Answer = { id: number; lines: Token[][] | null };

const plain = (text: string): Token[][] =>
  text.split("\n").map((line) => [{ text: line, type: null }]);

let worker: Worker | null = null;
let broken = false;
let nextId = 0;
const waiting = new Map<number, (lines: Token[][] | null) => void>();

function shared(): Worker {
  if (worker) return worker;
  worker = new Worker(new URL("./codeTokens.ts", import.meta.url), { type: "module" });
  worker.onmessage = ({ data }: MessageEvent<Answer>) => {
    const done = waiting.get(data?.id);
    waiting.delete(data?.id);
    done?.(data.lines);
  };
  worker.onerror = () => {
    broken = true;
    for (const done of waiting.values()) done(null);
    waiting.clear();
  };
  return worker;
}

export function tokenize(text: string, language: string | null): Promise<Token[][]> {
  if (!language || !hasGrammar(language) || broken) return Promise.resolve(plain(text));
  const id = nextId++;
  return new Promise((resolve) => {
    waiting.set(id, (lines) => resolve(lines ?? plain(text)));
    try {
      shared().postMessage({ id, text, language });
    } catch {
      broken = true;
      waiting.delete(id);
      resolve(plain(text));
    }
  });
}
