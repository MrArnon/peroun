import type {
  AnsiSpan,
  Notebook,
  SlideDeck,
  SlideLayout,
  SlideLayoutDeck,
  SlideRun,
  SlideShape,
  SlideText,
  WidgetNode,
} from "../api";
import type { FakeTable } from "./viewerTable";

// Synthetic data for the viewer follow-up scenes: tables, a notebook with widgets and a deck.

type Cell = string | null;

// A spread of a row number, so neighbouring rows differ.
const mixed = (row: number) => {
  const h = Math.imul(row ^ 0x9e3779b9, 0x85ebca6b) >>> 0;
  return ((h ^ (h >>> 13)) >>> 0) % 1_000_003;
};
const day = (n: number) =>
  new Date(Date.UTC(2026, 0, 1) + (n % 365) * 86_400_000).toISOString().slice(0, 10);
const DEPOTS = ["south-yard", "east-dock", "west-dock", "central", "north-yard"];
const STATES = ["delivered", "in transit", "held"];

// Every tenth row from the eighth is a heavy north-yard load, so the scene's filter finds 1,234.
function shipmentRow(row: number): Cell[] {
  const mix = mixed(row);
  const heavy = row % 10 === 7;
  const depot = heavy ? "north-yard" : DEPOTS[mix % DEPOTS.length];
  const weight = heavy ? 20.5 + (mix % 300) / 10 : 1 + (mix % 190) / 10;
  return [
    String(500_001 + row),
    day(row),
    depot,
    weight.toFixed(1),
    mix % 89 === 0 ? null : STATES[mix % STATES.length],
  ];
}

export const SHIPMENTS: FakeTable = {
  info: {
    format: "csv",
    sheets: [],
    sheet: 0,
    columns: [
      { name: "shipment_id", type: "number" },
      { name: "shipped", type: "date" },
      { name: "depot", type: "text" },
      { name: "weight_kg", type: "number" },
      { name: "status", type: "text" },
    ],
    rows: 12_345,
    counting: false,
    header: true,
    delimiter: ",",
    encoding: "UTF-8",
    sort: null,
    note: null,
    isolated: false,
    filtered: null,
    filtering: false,
  },
  draw: shipmentRow,
  filterable: { step: 10, first: 7 },
};

const SENSORS = ["demo-sensor-a", "demo-sensor-b", "demo-sensor-c", "demo-sensor-d"];

function readingRow(row: number): Cell[] {
  const mix = mixed(row) % 65_537;
  return [
    SENSORS[row % SENSORS.length],
    `${day(Math.floor(row / 96))} ${String(Math.floor((row % 96) / 4)).padStart(2, "0")}:${String((row % 4) * 15).padStart(2, "0")}:00`,
    (12 + (mix % 140) / 10).toFixed(1),
    String(35 + (mix % 40)),
    (3.1 + (mix % 9) / 100).toFixed(2),
    mix % 53 === 0 ? "false" : "true",
  ];
}

export const READINGS: FakeTable = {
  info: {
    format: "parquet",
    sheets: [],
    sheet: 0,
    columns: [
      { name: "sensor", type: "text" },
      { name: "read_at", type: "date" },
      { name: "temperature_c", type: "number" },
      { name: "humidity_pct", type: "number" },
      { name: "battery_v", type: "number" },
      { name: "ok", type: "bool" },
    ],
    rows: 48_000,
    counting: false,
    header: true,
    delimiter: null,
    encoding: null,
    sort: null,
    note: null,
    isolated: true,
    filtered: null,
    filtering: false,
  },
  draw: readingRow,
};

/** What the fake query tool answers: a grouped count, an error, or the file's rows cut. */
export function queryResult(sql: string, file: FakeTable): FakeTable | string {
  if (!/\bfrom\s+t\b/i.test(sql)) return "Catalog Error: Table with name tt does not exist!";
  if (/group\s+by/i.test(sql)) {
    const rows: Cell[][] = DEPOTS.map((d, i) => [d, String(2_469 - i * 211)]);
    return {
      info: {
        ...file.info,
        format: "csv",
        columns: [
          { name: "depot", type: "text" },
          { name: "shipments", type: "number" },
        ],
        rows: rows.length,
        delimiter: null,
        encoding: null,
        isolated: false,
        filtered: null,
      },
      sheets: [{ name: "", columns: [], rows }],
    };
  }
  return {
    info: {
      ...file.info,
      format: "csv",
      rows: 10_000,
      delimiter: null,
      encoding: null,
      isolated: false,
      filtered: null,
    },
    draw: (row) => file.draw?.(row * 2 + 1, false) ?? [],
  };
}

const span = (text: string, more: Partial<AnsiSpan> = {}): AnsiSpan => ({
  text,
  fg: null,
  bg: null,
  bold: false,
  italic: false,
  underline: false,
  ...more,
});

const widget = (model: string, more: Partial<WidgetNode> = {}): WidgetNode => ({
  model,
  label: null,
  value: null,
  min: null,
  max: null,
  options: [],
  selected: [],
  orientation: null,
  titles: [],
  image: null,
  html: null,
  outputs: [],
  children: [],
  shown: true,
  ...more,
});

const TRACE: AnsiSpan[][] = [
  [span("-".repeat(75), { fg: 1 })],
  [
    span("ValueError", { fg: 1, bold: true }),
    span("                                Traceback (most recent call last)"),
  ],
  [
    span("Cell ", { fg: 2 }),
    span("In[3]", { fg: 2, bold: true }),
    span(", line "),
    span("1", { fg: 6 }),
  ],
  [
    span("----> 1", { fg: 2, bold: true }),
    span(" run(steps"),
    span(".", { fg: 1 }),
    span("value, mode"),
    span("=", { fg: 1 }),
    span("mode"),
    span(".", { fg: 1 }),
    span("value)"),
  ],
  [],
  [
    span("File ", { fg: 2 }),
    span("/work/demo/beta/notebooks/runner.py:12", { fg: 2 }),
    span(", in "),
    span("run", { fg: 6 }),
    span("(steps, mode)"),
  ],
  [
    span("     10", { fg: 2 }),
    span(" "),
    span("def", { fg: 2, bold: true }),
    span(" run(steps, mode):"),
  ],
  [
    span("---> 12", { fg: 2, bold: true }),
    span("     "),
    span("raise", { fg: 2, bold: true }),
    span(" ValueError("),
    span('"steps must be at most 30"', { fg: 3 }),
    span(")"),
  ],
  [span("ValueError", { fg: 1, bold: true }), span(": steps must be at most 30")],
];

export const TUNING: Notebook = {
  language: "python",
  truncated: false,
  cells: [
    {
      kind: "markdown",
      source: "# Tuning run\n\nA still copy of the controls the run used, from the saved state.",
      attachments: {},
    },
    {
      kind: "code",
      executionCount: 2,
      source: [
        "import demo_widgets as w",
        "",
        'steps = w.IntSlider(value=40, min=0, max=100, description="Steps")',
        'mode = w.Dropdown(options=["fast", "steady", "careful"], value="steady", description="Mode")',
        "w.HBox([steps, mode])",
      ].join("\n"),
      outputs: [
        {
          kind: "widget",
          reason: null,
          widget: widget("HBox", {
            children: [
              widget("IntSlider", { label: "Steps", value: 40, min: 0, max: 100 }),
              widget("Dropdown", {
                label: "Mode",
                options: ["fast", "steady", "careful"],
                selected: [1],
                value: "steady",
              }),
            ],
          }),
        },
      ],
    },
    {
      kind: "code",
      executionCount: 3,
      source: "run(steps.value, mode=mode.value)",
      outputs: [
        {
          kind: "error",
          name: "ValueError",
          value: "steps must be at most 30",
          traceback: TRACE.map((line) => line.map((s) => s.text).join("")),
          tracebackSpans: TRACE,
        },
      ],
    },
  ],
};

const EMU = 914_400;
const run = (text: string, size: number, colour: string, bold = false): SlideRun => ({
  text,
  size,
  bold,
  italic: false,
  underline: false,
  colour,
  font: null,
});
const body = (
  lines: { text: string; size: number; colour: string; bold?: boolean; level?: number }[],
  align: "left" | "center" = "left",
  bullet: string | null = null,
): SlideText => ({
  insets: [91_440, 45_720, 91_440, 45_720],
  anchor: "top",
  fontScale: 1,
  paragraphs: lines.map((l) => ({
    align,
    level: l.level ?? 0,
    indent: bullet ? (l.level ?? 0) * 0.4 * EMU : 0,
    bullet,
    runs: [run(l.text, l.size, l.colour, l.bold)],
  })),
});
const at = (x: number, y: number, w: number, h: number) => ({
  x: x * EMU,
  y: y * EMU,
  w: w * EMU,
  h: h * EMU,
  rotation: 0,
  flipH: false,
  flipV: false,
});
const box = (where: ReturnType<typeof at>, text: SlideText, fill: string | null = null) =>
  ({ ...where, kind: "box", geometry: "rect", fill, line: null, text }) as SlideShape;

const INK = "#1f3d5a";
const cell = (text: string, header: boolean, fill: string | null) => ({
  text: body([{ text, size: 14, colour: header ? "#ffffff" : INK, bold: header }]),
  fill,
  span: 1,
  rowSpan: 1,
});
const TABLE_ROWS = [
  ["Depot", "Shipments", "On time"],
  ["north-yard", "4,210", "98%"],
  ["south-yard", "3,980", "97%"],
  ["east-dock", "2,115", "95%"],
];

const SLIDES: SlideLayout[] = [
  {
    number: 1,
    hidden: false,
    background: { colour: "#ffffff" },
    notes: "Mention that every depot name is made up.",
    shapes: [
      box(
        at(0.6, 0.3, 12, 0.9),
        body([{ text: "Demo quarter in review", size: 30, colour: INK, bold: true }]),
      ),
      box(
        at(0.6, 1.3, 6.2, 2.6),
        body(
          [
            { text: "Three new depots opened", size: 18, colour: INK },
            { text: "Late shipments fell to 2%", size: 18, colour: INK },
            { text: "The north yard led the change", size: 14, colour: "#4a6075", level: 1 },
            { text: "Next: weekend loading", size: 18, colour: INK },
          ],
          "left",
          "•",
        ),
      ),
      {
        ...at(7.4, 1.3, 4.6, 2.6),
        kind: "picture",
        part: "ppt/media/image1.png",
        crop: [0, 0, 0, 0],
      },
      {
        ...at(0.6, 4.3, 6, 2.4),
        kind: "table",
        columns: [2.4, 1.8, 1.8].map((w) => w * EMU),
        rows: TABLE_ROWS.map((cells, r) => ({
          height: 0.6 * EMU,
          cells: cells.map((t) => cell(t, r === 0, r === 0 ? INK : r % 2 ? "#eef3f8" : null)),
        })),
      },
      { ...at(7.4, 4.2, 4.6, 2.6), kind: "missing", label: "Chart not shown" },
    ],
  },
  {
    number: 2,
    hidden: false,
    background: { colour: INK },
    notes: null,
    shapes: [
      box(
        at(1, 2.6, 11.33, 1.2),
        body([{ text: "Next quarter", size: 40, colour: "#ffffff", bold: true }], "center"),
      ),
      box(
        at(1, 3.9, 11.33, 0.8),
        body(
          [{ text: "Weekend loading and two more depots", size: 20, colour: "#cfe0f0" }],
          "center",
        ),
      ),
    ],
  },
];

export const QUARTER_LAYOUT: SlideLayoutDeck = {
  width: 12_192_000,
  height: 6_858_000,
  slides: SLIDES,
  truncated: false,
};

export const QUARTER_OUTLINE: SlideDeck = {
  thumbnail: null,
  truncated: false,
  slides: [
    {
      number: 1,
      hidden: false,
      title: "Demo quarter in review",
      notes: "Mention that every depot name is made up.",
      blocks: [
        {
          kind: "text",
          paragraphs: [
            { level: 0, bullet: true, text: "Three new depots opened" },
            { level: 0, bullet: true, text: "Late shipments fell to 2%" },
            { level: 1, bullet: true, text: "The north yard led the change" },
            { level: 0, bullet: true, text: "Next: weekend loading" },
          ],
        },
        { kind: "picture", name: "image1.png" },
        { kind: "table", rows: TABLE_ROWS },
      ],
    },
    {
      number: 2,
      hidden: false,
      title: "Next quarter",
      notes: null,
      blocks: [
        {
          kind: "text",
          paragraphs: [{ level: 0, bullet: false, text: "Weekend loading and two more depots" }],
        },
      ],
    },
  ],
};
