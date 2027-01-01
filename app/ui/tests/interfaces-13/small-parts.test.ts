import { afterEach, expect, test, vi } from "vitest";

afterEach(() => {
  vi.restoreAllMocks();
  vi.resetModules();
});

const agentAs = (userAgent: string) =>
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(userAgent);

test("os_name_reads_the_user_agent", async () => {
  const cases: [string, string][] = [
    [
      "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5) AppleWebKit/605.1.15 (KHTML, like Gecko)",
      "mac",
    ],
    ["Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko)", "windows"],
    ["Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko)", "linux"],
    ["Mozilla/5.0 (X11; Ubuntu; Linux aarch64) AppleWebKit/605.1.15", "linux"],
  ];
  for (const [userAgent, want] of cases) {
    vi.resetModules();
    agentAs(userAgent);
    const { osName } = await import("../../src/ui/platform");
    expect(osName(), userAgent).toBe(want);
    vi.restoreAllMocks();
  }
});

test("continues_list_notifies", async () => {
  const list = await import("../../src/workspace/continuesList");
  expect(list.continues()).toStrictEqual([]);
  const heard = vi.fn();
  const stop = list.subscribeContinues(heard);
  const one = [
    { key: "fake-agent-1", name: "Fake one", kind: "chat", state: "continue", at: 1_800_000_000 },
  ] as Parameters<typeof list.setContinues>[0];
  list.setContinues(one);
  expect(heard).toHaveBeenCalledTimes(1);
  expect(list.continues()).toStrictEqual(one);

  stop();
  list.setContinues([]);
  expect(heard).toHaveBeenCalledTimes(1);
  expect(list.continues()).toStrictEqual([]);
});
