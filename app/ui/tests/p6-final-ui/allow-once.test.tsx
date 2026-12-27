import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import { PermissionCard } from "../../src/chat/PermissionCard";

afterEach(cleanup);

const card = (extra: Partial<Extract<AgentEvent, { kind: "permissionRequest" }>>) => {
  const onRespond = vi.fn();
  const event: AgentEvent = {
    kind: "permissionRequest",
    requestId: "p-1",
    toolName: "edit",
    input: { file_path: "/tmp/fake.txt" },
    canAllowAlways: true,
    ...extra,
  };
  render(<PermissionCard event={event} status="pending" summary={null} onRespond={onRespond} />);
  return onRespond;
};

test("a_request_without_a_one_time_approval_offers_no_allow_once", () => {
  const onRespond = card({ canAllowOnce: false });
  expect(screen.queryByRole("button", { name: "Allow once" })).toBeNull();
  expect(screen.getByRole("button", { name: "Always allow" })).toBeTruthy();
  fireEvent.keyDown(screen.getByRole("button", { name: "Deny" }).closest(".card") as Element, {
    key: "Enter",
  });
  expect(onRespond).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Deny" }));
  expect(onRespond).toHaveBeenCalledWith({ kind: "permission", decision: "deny" });
});

test("allow_once_stays_when_the_field_is_absent_or_true", () => {
  card({});
  expect(screen.getByRole("button", { name: "Allow once" })).toBeTruthy();
  cleanup();
  const onRespond = card({ canAllowOnce: true });
  fireEvent.click(screen.getByRole("button", { name: "Allow once" }));
  expect(onRespond).toHaveBeenCalledWith({ kind: "permission", decision: "allowOnce" });
});
