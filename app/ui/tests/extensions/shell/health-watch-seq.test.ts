import { afterEach, expect, test, vi } from "vitest";

const tauri = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { extHealthWatch } from "../../../src/extensions/api";

afterEach(() => {
  vi.clearAllMocks();
  vi.useRealTimers();
});

test("every health watch call carries a strictly higher number", async () => {
  tauri.invoke.mockResolvedValue(undefined);
  vi.useFakeTimers();
  vi.setSystemTime(1_000_000);
  await extHealthWatch(true, "/work/alpha");
  await extHealthWatch(false, null);
  vi.setSystemTime(2_000_000);
  await extHealthWatch(true, "/work/beta");
  vi.setSystemTime(500_000);
  await extHealthWatch(false, null);
  await extHealthWatch(true, "/work/alpha");

  const calls = tauri.invoke.mock.calls;
  expect(calls.map(([name]) => name)).toEqual(Array(5).fill("ext_health_watch"));
  expect(calls.map(([, args]) => [args.on, args.folder])).toEqual([
    [true, "/work/alpha"],
    [false, null],
    [true, "/work/beta"],
    [false, null],
    [true, "/work/alpha"],
  ]);
  const seqs = calls.map(([, args]) => args.seq as number);
  expect(seqs[0]).toBe(1_000_000);
  expect(seqs[2]).toBe(2_000_000);
  for (let i = 1; i < seqs.length; i++) expect(seqs[i]).toBeGreaterThan(seqs[i - 1]);
  expect(seqs.every(Number.isSafeInteger)).toBe(true);
});
