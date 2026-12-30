// The page's sign-in stubs P11-T02 leaves for its lane, which deletes this file.
import { cleanup, render } from "@testing-library/react";
import { createElement } from "react";
import { afterEach, expect, test, vi } from "vitest";
import type { GuideProps } from "../../src/profiles/SignInGuide";

const tauri = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: tauri.listen }));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const SignInGuide = (await import("../../src/profiles/SignInGuide")).default;

test("the_guide_stub_renders_nothing", () => {
  const onEnd = vi.fn();
  const targets: GuideProps["target"][] = [
    { loginId: "login-fake-1", printed: null },
    { loginId: "login-fake-1", printed: "https://example.invalid/oauth/authorize?fake=1" },
    { ptyId: "pty-fake-1", title: "Sign in: fake-agent", login: true, choiceId: null },
    { ptyId: "pty-fake-2", title: "Sign in: fake-agent", login: false, choiceId: "fake-sso" },
  ];
  for (const target of targets) {
    const view = render(createElement(SignInGuide, { connection: "inherit", target, onEnd }));
    expect(view.container.innerHTML, JSON.stringify(target)).toBe("");
    view.unmount();
  }
  expect(onEnd).not.toHaveBeenCalled();
  expect(tauri.invoke).not.toHaveBeenCalled();
  expect(tauri.listen).not.toHaveBeenCalled();
});
