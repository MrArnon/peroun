import { type Mock, vi } from "vitest";
import { overview } from "./fixtures";

export const configMocks: Record<string, Mock> = {};

export const resetConfigApi = () => {
  for (const name of Object.keys(configMocks)) delete configMocks[name];
  configMocks.configOverview = vi.fn().mockResolvedValue(overview());
  configMocks.configStamps = vi.fn().mockResolvedValue("fake-stamp-1");
  configMocks.configOpen = vi.fn().mockResolvedValue("/fake/opened.md");
};

// Commands a test does not set up stay pending, so the view never acts on a made-up answer.
const pending = () => new Promise<never>(() => {});

export const createConfigApiMock = () => {
  if (!configMocks.configOverview) resetConfigApi();
  return new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) => (configMocks[name] ? configMocks[name](...args) : pending());
      },
      has: (_t, name: string) => name !== "then" && name !== "__esModule",
    },
  );
};

export const deferred = <T>() => {
  let resolve: (value: T) => void = () => {};
  let reject: (error: unknown) => void = () => {};
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
};
