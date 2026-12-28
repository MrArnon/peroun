import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { lastModels, rememberModels } from "../../src/chat/modelCache";
import {
  MODEL_CACHE_BYTES_MAX,
  MODEL_CACHE_KEYS_MAX,
  MODEL_CACHE_ROWS_MAX,
} from "../../src/releaseLimits";

type Rows = Parameters<typeof rememberModels>[1];

const STORAGE_KEY = "peroun.models.last";

const rowsOf = (n: number, description = ""): Rows =>
  Array.from({ length: n }, (_, i) => ({
    value: `fake-model-${i}`,
    displayName: `Fake ${i}`,
    description,
    effortLevels: ["low", "high"],
    resolvedModel: `fake-resolved-${i}`,
  })) as unknown as Rows;

beforeEach(() => {
  localStorage.clear();
});

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.clear();
});

test("model_cache_caps", () => {
  expect(MODEL_CACHE_KEYS_MAX).toBe(16);
  expect(MODEL_CACHE_ROWS_MAX).toBe(64);
  expect(MODEL_CACHE_BYTES_MAX).toBe(32_768);

  for (let i = 0; i < MODEL_CACHE_KEYS_MAX; i++) rememberModels(`fake-agent:p${i}`, rowsOf(1));
  rememberModels("fake-agent:p0", rowsOf(2));
  rememberModels(`fake-agent:p${MODEL_CACHE_KEYS_MAX}`, rowsOf(1));
  expect(lastModels("fake-agent:p1")).toBeNull();
  expect(lastModels("fake-agent:p0")).toHaveLength(2);
  for (let i = 2; i <= MODEL_CACHE_KEYS_MAX; i++) {
    expect(lastModels(`fake-agent:p${i}`), `p${i}`).toHaveLength(1);
  }

  localStorage.clear();
  rememberModels("fake-agent:rows", rowsOf(MODEL_CACHE_ROWS_MAX + 1));
  const kept = lastModels("fake-agent:rows");
  expect(kept).toHaveLength(MODEL_CACHE_ROWS_MAX);
  expect(kept?.[0]).toEqual({
    value: "fake-model-0",
    displayName: "Fake 0",
    description: "",
    effortLevels: ["low", "high"],
  });
  expect(localStorage.getItem(STORAGE_KEY)).not.toContain("fake-resolved-");

  rememberModels("fake-agent:small", rowsOf(3));
  const big = rowsOf(40, "x".repeat(1_000));
  expect(JSON.stringify(big).length).toBeGreaterThan(MODEL_CACHE_BYTES_MAX);
  rememberModels("fake-agent:big", big);
  expect(lastModels("fake-agent:big")).toBeNull();
  expect(lastModels("fake-agent:small")).toHaveLength(3);
  expect((localStorage.getItem(STORAGE_KEY) ?? "").length).toBeLessThanOrEqual(
    MODEL_CACHE_BYTES_MAX,
  );

  localStorage.setItem(STORAGE_KEY, "{not json");
  expect(lastModels("fake-agent:small")).toBeNull();
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new Error("fake storage failure");
  });
  expect(lastModels("fake-agent:small")).toBeNull();
});
