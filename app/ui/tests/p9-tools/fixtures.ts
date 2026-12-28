export type FakeTool = {
  kind: "tool";
  toolUseId: string;
  name: string;
  input: unknown;
  result: { text: string; isError: boolean } | null;
};

export const lines = (count: number, word: string) =>
  Array.from({ length: count }, (_, i) => `${word} line ${i + 1}`).join("\n");

export const finished = (name: string, input: unknown, id = `t-fake-${name}`): FakeTool => ({
  kind: "tool",
  toolUseId: id,
  name,
  input,
  result: { text: `FAKE-RESULT-${id}`, isError: false },
});

const FILE = "/fake/work/fake-notes.txt";

export const TOOLS: [string, unknown][] = [
  ["Bash", { command: "echo fake-run", description: "Fake run" }],
  ["Read", { file_path: FILE }],
  ["Write", { file_path: FILE, content: lines(4, "fake written") }],
  ["Edit", { file_path: FILE, old_string: lines(2, "fake old"), new_string: lines(3, "fake new") }],
  [
    "MultiEdit",
    {
      file_path: FILE,
      edits: [
        { old_string: "fake alpha", new_string: "fake omega" },
        { old_string: "", new_string: "fake fresh" },
      ],
    },
  ],
  [
    "NotebookEdit",
    { notebook_path: "/fake/work/fake.ipynb", cell_id: "fake-cell", new_source: "print(1)" },
  ],
  ["Glob", { pattern: "**/*.fake" }],
  ["Grep", { pattern: "fake-needle", path: "/fake/work" }],
  ["LS", { path: "/fake/work" }],
  ["WebFetch", { url: "https://fake.invalid/page", prompt: "Fake summary" }],
  ["WebSearch", { query: "fake query" }],
  ["Task", { description: "Fake subtask", prompt: "Fake prompt", subagent_type: "fake-kind" }],
  ["Agent", { description: "Fake subtask", prompt: "Fake prompt", subagent_type: "fake-kind" }],
  ["TodoWrite", { todos: [{ content: "Fake step", status: "pending", activeForm: "Faking" }] }],
  ["mcp__fake-server__fake_tool", { fake_arg: "fake value" }],
  ["Tool", { title: "Fake other step", kind: "other" }],
  ["Tool", { title: "Fake run step", kind: "execute", command: "fake-cmd" }],
  [
    "Tool",
    {
      title: "Edit /fake/work/fake-one.txt",
      kind: "edit",
      file_path: "/fake/work/fake-one.txt",
      old_string: "fake one",
      new_string: "fake two",
    },
  ],
  ["Search", { title: "Fake search for widgets", kind: "search" }],
  ["Fetch", { title: "Fake fetch", kind: "fetch" }],
  ["FakeUnknownTool", { fake: true }],
];
