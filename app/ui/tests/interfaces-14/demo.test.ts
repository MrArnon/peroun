import { invoke } from "@tauri-apps/api/core";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, expect, test } from "vitest";
import { installFake } from "../../src/demo/fake";
import { DEMO_STATES, sceneFor } from "../../src/demo/scenes";
import { read, readIfThere } from "../interfaces-10/source";

type SceneState = Parameters<typeof sceneFor>[0];
type Loose = Record<string, unknown>;

const P14 = ["p14-agent-connection", "p14-agent-guide", "p14-sign-in-chooser", "p14-side-by-side"];

afterEach(() => {
  clearMocks();
  localStorage.clear();
});

test("the_p14_scenes_are_named", () => {
  const ids = DEMO_STATES.map((s) => s.id as string);
  for (const id of P14) {
    expect(ids, id).toContain(id);
    const scene = sceneFor(id as SceneState, Date.now());
    expect(scene, id).toBeTruthy();
  }
  for (const rel of ["app/ui/src/demo/release131.ts", "app/ui/src/demo/release131Chooser.ts"]) {
    expect(readIfThere(rel), `${rel} is the lanes' module`).not.toBeNull();
  }
  const scenes = read("app/ui/src/demo/scenes.ts");
  expect(scenes).toMatch(/["']\.\/release131(?:\.ts)?["']/);
  expect(scenes).toMatch(/["']\.\/release131Chooser(?:\.ts)?["']/);
});

const ROWS = [
  {
    id: "codex-acp",
    command: "codex-acp",
    kind: "folder",
    ready: true,
    missing: null,
    unavailable: null,
    why: "It keeps its sign-in in a folder Peroun gives it, so it can have more than one account.",
    step: null,
    signOut: null,
  },
  {
    id: "copilot",
    command: "copilot",
    kind: "own",
    ready: true,
    missing: null,
    unavailable: null,
    why: "Fake reason.",
    step: null,
    signOut: "Run the fake sign-out.",
  },
];

const AGENT_CONNECTION = {
  id: "agent-demo-1",
  name: "Demo agent connection",
  kind: { type: "agentAccount", agent: "codex-acp" },
  models: null,
  defaultModel: null,
  hasSecret: false,
};

// The scene's own list of connections, wherever the scene keeps it.
const profilesOf = (scene: Loose): unknown[] => {
  for (const value of Object.values(scene)) {
    if (
      Array.isArray(value) &&
      value.some((p) => {
        const kind = (p as Loose | null)?.kind as Loose | null | undefined;
        return typeof kind?.type === "string" && typeof (p as Loose).id === "string";
      })
    )
      return value;
  }
  const made: unknown[] = [{ id: "inherit", name: "Use my settings", kind: { type: "inherit" } }];
  scene.profiles = made;
  return made;
};

test("the_demo_answers_the_new_calls", async () => {
  const scene = sceneFor("p14-sign-in-chooser" as SceneState, Date.now()) as unknown as Loose;
  const status = { state: "authenticated", account: "demo-user@example.invalid" };
  scene.accountRows = ROWS;
  scene.ownStatus = { copilot: status };
  profilesOf(scene).push(AGENT_CONNECTION);
  installFake(scene as unknown as Parameters<typeof installFake>[0]);

  expect(await invoke("agents_account_rows")).toEqual(ROWS);
  const opened = (await invoke("agents_own_sign_in", { id: "copilot" })) as Loose;
  expect(typeof opened.ptyId, "a fake tab").toBe("string");
  expect(await invoke("agents_auth_status", { id: "copilot", check: false })).toEqual(status);
  expect(await invoke("agents_auth_status", { id: "copilot", check: true })).toEqual(status);
  const connection = await invoke("account_auth_status", { connection: AGENT_CONNECTION.id });
  expect(connection, "an agent connection's status").toBeTypeOf("object");
  expect(connection).not.toBeNull();
});
