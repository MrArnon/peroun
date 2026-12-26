// Synthetic texts the viewer scenes open: a module before and after an edit, and a README.

const BETA_HEAD = `import { readFile } from "node:fs/promises";

export type RetryOptions = { attempts: number; delayMs: number };

const DEFAULTS: RetryOptions = { attempts: 3, delayMs: 200 };

/** Runs \`task\` until it succeeds or the retry budget is spent. */
export async function withRetry<T>(task: () => Promise<T>, options = DEFAULTS): Promise<T> {
  let last: unknown;
  for (let attempt = 1; attempt <= options.attempts; attempt++) {
    try {
      return await task();
    } catch (error) {
      last = error;
      await sleep(options.delayMs);
    }
  }
  throw last;
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export async function loadConfig(path: string): Promise<Record<string, string>> {
  const text = await withRetry(() => readFile(path, "utf8"));
  const entries: Record<string, string> = {};
  // Lines without "=" become keys without a value.
  for (const line of text.split("\\n")) {
    const [key, value] = line.split("=");
    entries[key] = value;
  }
  return entries;
}
`;

const BETA_NOW = `import { readFile } from "node:fs/promises";

export type RetryOptions = { attempts: number; delayMs: number; factor: number };

const DEFAULTS: RetryOptions = { attempts: 5, delayMs: 200, factor: 2 };

/** Runs \`task\` until it succeeds or the retry budget is spent. */
export async function withRetry<T>(task: () => Promise<T>, options = DEFAULTS): Promise<T> {
  let last: unknown;
  let delay = options.delayMs;
  for (let attempt = 1; attempt <= options.attempts; attempt++) {
    try {
      return await task();
    } catch (error) {
      last = error;
      await sleep(delay);
      delay *= options.factor;
    }
  }
  throw last;
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export async function loadConfig(path: string): Promise<Record<string, string>> {
  const text = await withRetry(() => readFile(path, "utf8"));
  const entries: Record<string, string> = {};
  for (const line of text.split("\\n")) {
    if (line.trim() === "") continue;
    const [key, value] = line.split("=");
    entries[key.trim()] = value.trim();
  }
  return entries;
}
`;

export const BETA = { head: BETA_HEAD, now: BETA_NOW, line: 17, find: "retry" };

export const README = `# Sync job

Copies the nightly export into the reporting store and retries a failed batch with a growing
delay. See [the guide](docs/guide.md) for the settings.

![The pipeline at a glance](docs/pipeline.png)

## Settings

| Key | Default | Meaning |
| --- | ---: | --- |
| \`attempts\` | 5 | Tries before the batch fails |
| \`delayMs\` | 200 | Wait before the second try |
| \`factor\` | 2 | Growth of the wait per try |

## Running it

\`\`\`sh
npm run sync -- --from 2026-12-01 --dry-run
\`\`\`

![Build status](https://status.example.test/badge.svg)

- [x] Retries with backoff
- [ ] Alerts on the third failure
`;

export const GUIDE = "# Guide\n\nThe settings live in `sync.config`.\n";
