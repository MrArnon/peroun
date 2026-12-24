import { afterEach, expect, test, vi } from "vitest";
import {
  clampEffort,
  type FilterFn,
  type ResolveFn,
  readAgentSettings,
  SETTINGS_READ_TIMEOUT_MS,
  UNKNOWN_SETTINGS,
} from "../src/claude/settings.js";

type ResolveOpts = Parameters<ResolveFn>[0];

const resolveWith = (result: unknown) => vi.fn<ResolveFn>(async () => result);

const filterTo = (result: unknown) => vi.fn<FilterFn>(() => result);

const optsOf = (resolve: ReturnType<typeof resolveWith>): ResolveOpts => {
  expect(resolve).toHaveBeenCalledTimes(1);
  return resolve.mock.calls[0]?.[0] as ResolveOpts;
};

afterEach(() => {
  vi.useRealTimers();
});

test("reads_model_effort_and_mode", async () => {
  const resolved = { effective: { model: "m-1", effortLevel: "low" } };
  const resolve = resolveWith(resolved);
  const filter = filterTo({ permissions: { defaultMode: "plan" } });
  const snapshot = await readAgentSettings("/tmp/work", { resolve, filter, platform: "darwin" });
  expect(snapshot).toEqual({ model: "m-1", effort: "low", mode: "plan" });
  const opts = optsOf(resolve);
  expect(opts.cwd).toBe("/tmp/work");
  expect(opts.settingSources).toEqual(["user", "project", "local"]);
  expect(filter).toHaveBeenCalledWith(resolved);

  for (const mode of ["auto", "plan", "acceptEdits", "default", "dontAsk", "bypassPermissions"]) {
    const s = await readAgentSettings("/tmp/work", {
      resolve: resolveWith({ effective: {} }),
      filter: filterTo({ permissions: { defaultMode: mode } }),
      platform: "darwin",
    });
    expect(s.mode).toBe(mode);
  }
  for (const effort of ["low", "medium", "high", "xhigh", "max"]) {
    const s = await readAgentSettings("/tmp/work", {
      resolve: resolveWith({ effective: { effortLevel: effort } }),
      filter: filterTo({}),
      platform: "darwin",
    });
    expect(s.effort).toBe(effort);
  }
});

test("mode_comes_from_the_filtered_settings", async () => {
  const snapshot = await readAgentSettings("/tmp/work", {
    resolve: resolveWith({
      effective: { model: "m-1", permissions: { defaultMode: "acceptEdits" } },
    }),
    filter: filterTo({ permissions: {} }),
    platform: "darwin",
  });
  expect(snapshot.mode).toBe("default");
  expect(snapshot.model).toBe("m-1");
});

test("missing_or_odd_values", async () => {
  const odd = await readAgentSettings("/tmp/work", {
    resolve: resolveWith({ effective: { effortLevel: "turbo" } }),
    filter: filterTo({ permissions: { defaultMode: "sideways" } }),
    platform: "darwin",
  });
  expect(odd).toEqual({ model: null, effort: null, mode: "default" });

  const wrongTypes = await readAgentSettings("/tmp/work", {
    resolve: resolveWith({ effective: { model: "", effortLevel: 2 } }),
    filter: filterTo({ permissions: { defaultMode: 3 } }),
    platform: "darwin",
  });
  expect(wrongTypes).toEqual({ model: null, effort: null, mode: "default" });

  const empty = await readAgentSettings("/tmp/work", {
    resolve: resolveWith({ effective: {} }),
    filter: filterTo({}),
    platform: "darwin",
  });
  expect(empty).toEqual({ model: null, effort: null, mode: "default" });
});

test("registry_skipped_on_windows_only", async () => {
  const onWindows = resolveWith({ effective: {} });
  await readAgentSettings("C:\\work", {
    resolve: onWindows,
    filter: filterTo({}),
    platform: "win32",
  });
  const winOpts = optsOf(onWindows);
  expect(typeof winOpts.readRegistryPolicy).toBe("function");
  expect(winOpts.readRegistryPolicy?.()).toEqual({ hklm: null, hkcu: null });

  const onMac = resolveWith({ effective: {} });
  await readAgentSettings("/tmp/work", {
    resolve: onMac,
    filter: filterTo({}),
    platform: "darwin",
  });
  expect(optsOf(onMac).readRegistryPolicy).toBeUndefined();
});

test("failure_and_hang_are_unknown", async () => {
  expect(UNKNOWN_SETTINGS).toEqual({ model: null, effort: null, mode: null });
  expect(SETTINGS_READ_TIMEOUT_MS).toBe(3000);
  const filter = filterTo({ permissions: { defaultMode: "plan" } });

  const throwing = vi.fn<ResolveFn>(() => {
    throw new Error("settings unreadable");
  });
  await expect(
    readAgentSettings("/tmp/work", { resolve: throwing, filter, platform: "darwin" }),
  ).resolves.toEqual(UNKNOWN_SETTINGS);

  const rejecting = vi.fn<ResolveFn>(async () => {
    throw new Error("settings unreadable");
  });
  await expect(
    readAgentSettings("/tmp/work", { resolve: rejecting, filter, platform: "darwin" }),
  ).resolves.toEqual(UNKNOWN_SETTINGS);

  const badFilter = vi.fn<FilterFn>(() => {
    throw new Error("filter failed");
  });
  await expect(
    readAgentSettings("/tmp/work", {
      resolve: resolveWith({ effective: { model: "m-1" } }),
      filter: badFilter,
      platform: "darwin",
    }),
  ).resolves.toEqual(UNKNOWN_SETTINGS);

  vi.useFakeTimers();
  const never = () => new Promise<unknown>(() => {});

  let bounded: unknown;
  void readAgentSettings("/tmp/work", {
    resolve: never,
    filter,
    platform: "darwin",
    timeoutMs: 100,
  }).then((s) => {
    bounded = s;
  });
  await vi.advanceTimersByTimeAsync(99);
  expect(bounded).toBeUndefined();
  await vi.advanceTimersByTimeAsync(1);
  expect(bounded).toEqual(UNKNOWN_SETTINGS);

  let byDefault: unknown;
  void readAgentSettings("/tmp/work", { resolve: never, filter, platform: "darwin" }).then((s) => {
    byDefault = s;
  });
  await vi.advanceTimersByTimeAsync(SETTINGS_READ_TIMEOUT_MS - 1);
  expect(byDefault).toBeUndefined();
  await vi.advanceTimersByTimeAsync(1);
  expect(byDefault).toEqual(UNKNOWN_SETTINGS);
});

test("clamp_effort", () => {
  expect(clampEffort("max", ["low", "high"])).toBe("high");
  expect(clampEffort("low", ["medium", "high"])).toBe("medium");
  expect(clampEffort("high", [])).toBe("high");
  expect(clampEffort(null, ["low"])).toBeNull();
  expect(clampEffort("high", ["low", "high", "max"])).toBe("high");
  expect(clampEffort("medium", ["low", "high"])).toBe("low");
  expect(clampEffort("xhigh", ["high", "low", "max"])).toBe("high");
});
