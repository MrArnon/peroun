import { getCurrentWindow } from "@tauri-apps/api/window";
import { type Attention, notificationsEnabled } from "./workspace/attention";

// Only the state goes out: agent and user text may hold sensitive data.
const BODY: Record<Attention, string> = {
  needsYou: "needs your input",
  finished: "finished",
  failed: "failed",
};

export async function notifyAttention(title: string, state: Attention): Promise<void> {
  try {
    if (!notificationsEnabled()) return;
    if (await getCurrentWindow().isFocused()) return;
    // Loaded on first use, so the plugin stays out of the startup bundle.
    const plugin = await import("@tauri-apps/plugin-notification");
    const granted =
      (await plugin.isPermissionGranted()) || (await plugin.requestPermission()) === "granted";
    if (granted) plugin.sendNotification({ title, body: BODY[state] });
  } catch {
    // Notifications are a convenience; a platform without them changes nothing else.
  }
}

/** Zero clears the badge; platforms without a badge ignore it. */
export async function setBadge(count: number): Promise<void> {
  try {
    await getCurrentWindow().setBadgeCount(count > 0 ? count : undefined);
  } catch {}
}
