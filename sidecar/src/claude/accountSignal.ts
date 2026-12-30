// Whether an error from the default agent means its account is not signed in.

const NOT_SIGNED_IN = "authentication_failed";

/** The connection whose sign-in the error asks for, or null. */
export function accountSignal(event: unknown, connection: string): string | null {
  if (typeof event !== "object" || event === null || Array.isArray(event)) return null;
  const frame = event as { type?: unknown; error?: unknown };
  return frame.type === "assistant" && frame.error === NOT_SIGNED_IN ? connection : null;
}
