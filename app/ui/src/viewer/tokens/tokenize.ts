import { hasGrammar } from "./languages";

// A syntax class, or null for plain text.
export type Token = { text: string; type: string | null };

type Answer = { id: number; lines: Token[][] | null };

const plain = (text: string): Token[][] =>
  text.split("\n").map((line) => [{ text: line, type: null }]);

// A grammar that backtracks for this long is stuck; its worker is replaced.
export const TOKENIZE_TIMEOUT_MS = 20_000;

let worker: Worker | null = null;
let broken = false;
let nextId = 0;
const waiting = new Map<number, (lines: Token[][] | null) => void>();

function answerAllPlain() {
  for (const done of waiting.values()) done(null);
  waiting.clear();
}

function stuck() {
  worker?.terminate();
  worker = null;
  answerAllPlain();
}

function shared(): Worker {
  if (worker) return worker;
  worker = new Worker(new URL("./codeTokens.ts", import.meta.url), { type: "module" });
  worker.onmessage = ({ data }: MessageEvent<Answer>) => {
    const done = waiting.get(data?.id);
    waiting.delete(data?.id);
    done?.(data?.lines ?? null);
  };
  worker.onerror = () => {
    broken = true;
    answerAllPlain();
  };
  return worker;
}

export function tokenize(text: string, language: string | null): Promise<Token[][]> {
  if (!language || !hasGrammar(language) || broken) return Promise.resolve(plain(text));
  const id = nextId++;
  return new Promise((resolve) => {
    const timer = setTimeout(stuck, TOKENIZE_TIMEOUT_MS);
    waiting.set(id, (lines) => {
      clearTimeout(timer);
      resolve(lines ?? plain(text));
    });
    try {
      shared().postMessage({ id, text, language });
    } catch {
      broken = true;
      clearTimeout(timer);
      waiting.delete(id);
      resolve(plain(text));
    }
  });
}
