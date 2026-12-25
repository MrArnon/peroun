import { emit } from "@tauri-apps/api/event";
import { type ComposerState, REFUSED } from "./composer";
import { button, click, frames, typeInto, until } from "./drive";
import { sendAgentEvent } from "./fake";

const chat = (title: string) =>
  [...document.querySelectorAll<HTMLElement>("section.chat-view")].find(
    (s) => s.querySelector(".chat-title")?.textContent === title,
  );

const inChat = (title: string) => until(() => chat(title));

const boxIn = (scope: ParentNode = document) =>
  until(() => scope.querySelector<HTMLTextAreaElement>('textarea[aria-label="Message"]'));

const buttonIn = (scope: ParentNode, name: string) =>
  until(() =>
    [...scope.querySelectorAll<HTMLButtonElement>("button")].find(
      (b) => b.getAttribute("aria-label") === name || b.textContent?.trim() === name,
    ),
  );

const textShown = (text: string) => until(() => document.body.textContent?.includes(text));

const attach = async () => {
  await click("Attach files");
  await until(() => button("Remove login-form-screenshot.png"));
};

// The native drag reports physical pixels, as the webview's drop events do.
async function dragOver(box: HTMLElement) {
  await frames();
  const r = box.getBoundingClientRect();
  const s = window.devicePixelRatio || 1;
  const position = { x: (r.left + r.width / 2) * s, y: (r.top + r.height / 2) * s };
  await emit("tauri://drag-enter", { paths: ["/work/demo/atlas/notes.txt"], position });
  await emit("tauri://drag-over", { position });
}

const queue = async (title: string, texts: string[]) => {
  const scope = await inChat(title);
  for (const text of texts) {
    typeInto(await boxIn(scope), text);
    (await buttonIn(scope, "Queue message")).click();
    await until(() => scope.querySelector(`.queue-text[title="${text}"]`));
  }
  return scope;
};

const lastMessageMenu = async () => {
  const all = await until(() => {
    const found = document.querySelectorAll<HTMLButtonElement>(
      'button[aria-label="Message actions"]',
    );
    return found.length ? found : null;
  });
  all[all.length - 1].click();
  return until(() =>
    document.querySelector<HTMLElement>('[role="menu"][aria-label="Message actions"]'),
  );
};

const menuItem = async (menu: HTMLElement, name: string) => (await buttonIn(menu, name)).click();

const sessionRow = (id = "h1") =>
  until(() =>
    document.querySelector<HTMLElement>(`[aria-label="Sessions"] [data-session-id="${id}"]`),
  );

const rowMenu = async () => {
  const row = await sessionRow();
  const r = row.getBoundingClientRect();
  row.dispatchEvent(
    new MouseEvent("contextmenu", {
      bubbles: true,
      cancelable: true,
      clientX: r.left + 40,
      clientY: r.top + r.height / 2,
    }),
  );
  return until(() => document.querySelector<HTMLElement>('[role="menu"][aria-label="Session"]'));
};

export const COMPOSER_STEPS: Record<ComposerState, () => Promise<void>> = {
  attachments: async () => {
    const box = await boxIn();
    await attach();
    await click("Attach files");
    await textShown(REFUSED);
    typeInto(box, "Match the new login form to these screenshots.");
    const area = box.closest<HTMLElement>(".composer-box");
    if (area) await dragOver(area);
  },
  "image-preview": async () => {
    await attach();
    await click("Preview login-form-screenshot.png");
  },
  "mention-picker": async () => {
    const box = await boxIn();
    box.focus();
    typeInto(box, "Compare the form with @src");
    await until(() => document.querySelector('[role="listbox"][aria-label="Files and folders"]'));
  },
  "mode-cycle": async () => {
    const box = await boxIn();
    await until(() => button("Mode: Auto"));
    box.focus();
    box.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Tab", shiftKey: true, bubbles: true, cancelable: true }),
    );
    await until(() => button("Mode: Plan"));
  },
  queue: async () => {
    await queue("relay", ["Then update the changelog.", "And tag the release."]);
    await sendAgentEvent(
      "demo-relay",
      { kind: "turnEnd", isError: true, durationMs: 3100, text: "The build tool crashed." },
      100,
    );
    await textShown("Queue paused");
    const quarry = await queue("quarry", [
      "Next, rerun the build with the cache off.",
      "Then compare the two build logs and list every step that got slower.",
      "Finally, open an issue draft with the findings.",
    ]);
    const edits = quarry.querySelectorAll<HTMLButtonElement>(
      'button[aria-label="Edit queued message"]',
    );
    edits[1]?.click();
    const field = await until(() =>
      quarry.querySelector<HTMLInputElement>('input[aria-label="Queued message"]'),
    );
    typeInto(field, "Then compare the two build logs and list the three slowest steps.");
  },
  "message-actions": async () => {
    const box = await boxIn();
    await attach();
    typeInto(box, "Use these screenshots and @src/components for the new button.");
    await click("Send");
    await textShown("Both screenshots show the old button");
    await until(() => button("Send"));
    await lastMessageMenu();
  },
  "message-actions-running": async () => {
    await lastMessageMenu();
  },
  rewind: async () => {
    await menuItem(await lastMessageMenu(), "Rewind files to here");
    await textShown("Files rewound: 4 files");
  },
  tasks: async () => {
    (await until(() => button("2 tasks running"))).click();
    await until(() => document.querySelector('[aria-label="Tasks"]'));
  },
  changes: async () => {
    const open = await until(() =>
      [...document.querySelectorAll<HTMLButtonElement>("button")].find((b) =>
        b.getAttribute("aria-label")?.startsWith("Changes, "),
      ),
    );
    open.click();
    await textShown("<U+202E>");
  },
  "session-marks": async () => {
    await rowMenu();
  },
  "session-filter": async () => {
    await sessionRow("h6");
    await click("Filter: Archived");
  },
  "rename-dialog": async () => {
    await menuItem(await rowMenu(), "Rename…");
  },
  "terminal-tab": async () => {
    await click("Open a terminal in this folder");
    await until(() =>
      document
        .querySelector('[role="tab"][aria-selected="true"]')
        ?.textContent?.includes("Terminal — granite"),
    );
  },
  "fork-tab": async () => {
    await menuItem(await lastMessageMenu(), "Fork from here");
    await until(() => document.querySelectorAll('[role="tab"]').length > 1);
    // The fork's agent reports itself just after the tab opens.
    await frames();
  },
};
