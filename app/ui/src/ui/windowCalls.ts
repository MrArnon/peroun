import { invoke } from "@tauri-apps/api/core";

const label = "main";

export async function windowIsFocused(): Promise<boolean> {
  try {
    return await invoke<boolean>("plugin:window|is_focused", { label });
  } catch {
    return false;
  }
}

export async function windowSetBadge(count: number | undefined): Promise<void> {
  await invoke("plugin:window|set_badge_count", { label, value: count });
}

export async function windowSetTheme(theme: "light" | "dark" | null): Promise<void> {
  await invoke("plugin:window|set_theme", { label, value: theme });
}
