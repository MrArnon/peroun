import type { ModelOption } from "../agent-types";
import {
  MODEL_CACHE_BYTES_MAX,
  MODEL_CACHE_KEYS_MAX,
  MODEL_CACHE_ROWS_MAX,
} from "../releaseLimits";

const STORAGE_KEY = "peroun.models.last";

type Entry = [key: string, rows: ModelOption[]];

// Least recently written first; null when the storage cannot be read or holds something else.
function readAll(): Entry[] | null {
  try {
    const all = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "[]");
    const fine = (e: Entry) =>
      typeof e[0] === "string" &&
      Array.isArray(e[1]) &&
      e[1].every((r) => typeof r?.value === "string" && Array.isArray(r.effortLevels));
    return Array.isArray(all) && all.every(fine) ? all : null;
  } catch {
    return null;
  }
}

export function rememberModels(key: string, rows: ModelOption[]): void {
  const kept = rows
    .slice(0, MODEL_CACHE_ROWS_MAX)
    .map(({ value, displayName, description, effortLevels }) => ({
      value,
      displayName,
      description,
      effortLevels,
    }));
  const entries = (readAll() ?? []).filter(([k]) => k !== key);
  entries.push([key, kept]);
  const text = JSON.stringify(entries.slice(-MODEL_CACHE_KEYS_MAX));
  try {
    // A list that would pass the cap, or a full or blocked storage, keeps nothing new.
    if (new Blob([text]).size <= MODEL_CACHE_BYTES_MAX) localStorage.setItem(STORAGE_KEY, text);
  } catch {}
}

export function lastModels(key: string): ModelOption[] | null {
  return readAll()?.find(([k]) => k === key)?.[1] ?? null;
}
