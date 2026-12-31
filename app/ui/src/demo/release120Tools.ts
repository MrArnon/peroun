import { chatTab, dir, history, live, ready } from "./parts";
import type { DemoScene } from "./scenes";

const NAME = "tool-rows";
const at = (rel: string) => `${dir(NAME)}/${rel}`;
const READ = at("src/workspace/panes/layout/a-rather-long-module-name-for-the-check.ts");
const WRITTEN = at("docs/notes/a-long-written-note-that-needs-room.md");
const EDITED = at("src/chat/short.ts");
const LONG_NAME = "fake_server_with_a_long_name__fetch_every_record_from_the_remote_index";
const LONG_READ = "fake_server_with_a_long_name__read_one_file_from_the_project_folder_now";
const lines = (n: number) => Array.from({ length: n }, (_, i) => `line ${i + 1}`).join("\n");

const tool = (id: string, name: string, input: unknown) => ({
  type: "toolUse" as const,
  id,
  name,
  input,
});
const done = (id: string) => ({
  kind: "toolResult" as const,
  toolUseId: id,
  text: "fake output",
  isError: false,
});

const ROWS = history(
  ready(NAME),
  { kind: "userPrompt", text: "Tidy the panes module and note what changed." },
  {
    kind: "assistantMessage",
    messageId: "tr1",
    blocks: [
      tool("tr-1", "Read", { file_path: READ }),
      tool("tr-2", "Write", { file_path: WRITTEN, content: lines(182) }),
      tool("tr-3", "Edit", {
        file_path: EDITED,
        old_string: lines(3),
        new_string: lines(182),
      }),
      tool("tr-4", "Bash", { command: "npm test -- --run a-fairly-long-argument-list-here" }),
      tool("tr-5", LONG_NAME, { query: "every record" }),
      tool("tr-6", LONG_READ, { file_path: READ }),
    ],
  },
  ...["tr-1", "tr-2", "tr-3", "tr-4", "tr-5", "tr-6"].map(done),
  {
    kind: "assistantMessage",
    messageId: "tr2",
    blocks: [
      tool("tr-7", "Read", { file_path: EDITED }),
      tool("tr-8", "Read", { file_path: READ }),
    ],
  },
  ...["tr-7", "tr-8"].map(done),
);

/** One session whose tool rows carry file links, counts, long names and a group of reads. */
export function toolRowsScene(chat: DemoScene): DemoScene {
  return {
    ...chat,
    live: [live(NAME, "waiting")],
    history: { [`demo-${NAME}`]: ROWS },
    files: [READ, WRITTEN, EDITED],
    layout: { panes: [{ tabs: [chatTab(NAME)], active: chatTab(NAME) }], focus: 0 },
  };
}
