import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { vi } from "vitest";
import { mocks } from "../workspace/helpers";

export const CHOOSER = "Where do you want to sign in?";
// A row's or a card's own Sign in, not the constant "Sign in somewhere else…".
export const SIGN_IN = /^Sign in(?! somewhere else)/;

// Every Sign in opens the chooser first; this picks an entry by its name, else the one it focuses
// (the pressed connection's, or the default agent's).
export async function chooseWhere(name?: string | RegExp): Promise<void> {
  const dialog = await screen.findByRole("dialog", { name: CHOOSER });
  const entry = await waitFor(() => {
    const all = within(dialog)
      .getAllByRole("button")
      .filter((b) => b.hasAttribute("data-entry"));
    const found =
      name === undefined
        ? all.find((b) => b === document.activeElement)
        : all.find((b) => {
            const label = (b.textContent ?? "").trim();
            return typeof name === "string" ? label.startsWith(name) : name.test(label);
          });
    if (!found) throw new Error("no chooser entry yet");
    return found;
  });
  await act(async () => {
    fireEvent.click(entry);
  });
}

// The chooser offers only the connections the profile list holds; this adds one as an account.
export function offer(id: string, name: string = id): void {
  const before = mocks.profilesList;
  mocks.profilesList = vi.fn(async () => {
    const list = ((await before?.()) ?? []) as { id: string }[];
    const kind = { type: "account", signIn: "subscription" };
    const added = { id, name, kind, models: null, hasSecret: false };
    return list.some((p) => p.id === id) ? list : [...list, added];
  });
}
