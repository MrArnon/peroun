import { type ReactNode, useContext, useId } from "react";
import type { WidgetNode } from "../../api";
import { SandboxFrame } from "../frame/SandboxFrame";
import type { OpenFile } from "../openFile";
import { dataUrl, FramesContext, OMITTED, Output } from "./Output";

type Props = { node: WidgetNode; openFile: OpenFile };

const OFF = { disabled: true, "aria-disabled": true, tabIndex: -1 } as const;
const DOTS = "********";

const text = (v: WidgetNode["value"]) => (v === null ? "" : String(v));
const numbers = (v: WidgetNode["value"]) => text(v).match(/-?\d+(?:\.\d+)?(?:e[+-]?\d+)?/gi) ?? [];

function Group({
  node,
  legend,
  children,
}: {
  node: WidgetNode;
  legend: boolean;
  children: ReactNode;
}) {
  const name = node.label ?? node.model;
  return (
    // biome-ignore lint/a11y/noNoninteractiveTabindex: the still widget is reached as one stop
    <fieldset className="nb-widget" aria-label={name} tabIndex={0}>
      {legend && node.label !== null && <legend className="nb-w-label">{node.label}</legend>}
      {children}
    </fieldset>
  );
}

function Range({ node, at }: { node: WidgetNode; at: string }) {
  return (
    <input
      type="range"
      {...OFF}
      min={node.min ?? undefined}
      max={node.max ?? undefined}
      value={at}
    />
  );
}

function Slider({ node }: { node: WidgetNode }) {
  const pair = node.model.includes("Range");
  if (node.model.startsWith("Selection")) {
    const picked = node.selected.map((i) => node.options[i] ?? "");
    return (
      <>
        <input
          type="range"
          {...OFF}
          min={0}
          max={Math.max(node.options.length - 1, 0)}
          value={node.selected[0] ?? 0}
        />
        <span className="nb-w-value">{picked.join(" – ")}</span>
        <span className="nb-w-bounds">{`${node.options[0] ?? ""} – ${node.options.at(-1) ?? ""}`}</span>
      </>
    );
  }
  const values = pair ? numbers(node.value).slice(0, 2) : [text(node.value)];
  return (
    <>
      {values.map((v, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a slider has one or two thumbs
        <Range key={i} node={node} at={v} />
      ))}
      <span className="nb-w-value">{values.join(" – ")}</span>
      <span className="nb-w-bounds">{`${node.min ?? ""} – ${node.max ?? ""}`}</span>
    </>
  );
}

function Choices({ node }: { node: WidgetNode }) {
  const name = useId();
  const on = (i: number) => node.selected.includes(i);
  if (node.model === "RadioButtons")
    return node.options.map((option, i) => (
      // biome-ignore lint/suspicious/noArrayIndexKey: options may repeat
      <label key={i} className="nb-w-choice">
        <input type="radio" {...OFF} name={name} checked={on(i)} />
        <span>{option}</span>
      </label>
    ));
  if (node.model === "ToggleButtons")
    return (
      <span className="nb-w-buttons">
        {node.options.map((option, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: options may repeat
          <button key={i} type="button" {...OFF} aria-pressed={on(i)}>
            {option}
          </button>
        ))}
      </span>
    );
  const many = node.model === "SelectMultiple";
  const value = node.selected.map(String);
  return (
    <select
      {...OFF}
      multiple={many}
      size={node.model === "Dropdown" ? undefined : Math.max(node.options.length, 2)}
      value={many ? value : (value[0] ?? "")}
    >
      {!many && value.length === 0 && <option value="" />}
      {node.options.map((option, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: options may repeat
        <option key={i} value={String(i)}>
          {option}
        </option>
      ))}
    </select>
  );
}

function Titled({ node, openFile }: Props) {
  const tabs = node.model === "Tab";
  return node.children.map((child, i) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: children may repeat
    <section key={i} className="nb-w-section">
      <h4 className="nb-w-title" aria-current={tabs && node.selected[0] === i ? "true" : undefined}>
        {node.titles[i] ?? ""}
      </h4>
      <Widget node={child} openFile={openFile} />
    </section>
  ));
}

function Control({ node }: { node: WidgetNode }): ReactNode {
  const m = node.model;
  if (m.endsWith("Slider")) return <Slider node={node} />;
  if (m.endsWith("Progress"))
    return (
      <>
        <progress
          value={Number(node.value ?? 0) - (node.min ?? 0)}
          max={(node.max ?? 1) - (node.min ?? 0)}
        />
        <span className="nb-w-value">{`${text(node.value)} (${node.min ?? ""} – ${node.max ?? ""})`}</span>
      </>
    );
  if (m.endsWith("Text") && m !== "Text")
    return <input type="number" {...OFF} value={text(node.value)} />;
  if (m === "Text" || m === "Combobox")
    return <input type="text" {...OFF} value={text(node.value)} />;
  if (m === "Textarea") return <textarea {...OFF} value={text(node.value)} />;
  if (m === "Password") return <input type="password" {...OFF} value={DOTS} />;
  if (m === "Checkbox") return <input type="checkbox" {...OFF} checked={node.value === true} />;
  if (m === "ToggleButton" || m === "Button")
    return (
      <button
        type="button"
        {...OFF}
        aria-pressed={m === "Button" ? undefined : node.value === true}
      >
        {node.label ?? text(node.value)}
      </button>
    );
  if (m === "Valid")
    return <span className="nb-w-value">{node.value === true ? "Valid" : "Invalid"}</span>;
  if (node.options.length > 0) return <Choices node={node} />;
  return node.value === null ? null : <span className="nb-w-value">{text(node.value)}</span>;
}

export function Widget({ node, openFile }: Props) {
  const frames = useContext(FramesContext);
  const m = node.model;
  if (!node.shown) return <p className="nb-omitted">{`Widget not shown: ${m}`}</p>;
  const kids = () =>
    node.children.map((child, i) => (
      // biome-ignore lint/suspicious/noArrayIndexKey: children may repeat
      <Widget key={i} node={child} openFile={openFile} />
    ));
  if (m.endsWith("Box")) {
    const row = m === "HBox" || (m === "Box" && node.orientation !== "vertical");
    return <div className={row ? "nb-w-row" : "nb-w-column"}>{kids()}</div>;
  }
  if (m === "Tab" || m === "Accordion")
    return (
      <div className="nb-w-column">
        <Titled node={node} openFile={openFile} />
      </div>
    );
  if (m === "Stack") {
    const child = node.children[node.selected[0] ?? 0];
    return child ? <Widget node={child} openFile={openFile} /> : null;
  }
  if (m === "Output")
    return node.outputs.map((output, i) => (
      // biome-ignore lint/suspicious/noArrayIndexKey: outputs have no identity of their own
      <Output key={i} output={output} openFile={openFile} />
    ));
  if (node.html !== null) {
    if (frames && !frames.has(node)) return OMITTED;
    return <SandboxFrame html={node.html} title={node.label ?? "HTML widget"} height={160} />;
  }
  if (node.image)
    return (
      <img className="nb-image" src={dataUrl(node.image)} alt={node.label ?? "Widget image"} />
    );
  if (m === "Label" && node.label === null)
    return <span className="nb-w-value">{text(node.value)}</span>;
  const inLabel = m === "Button" || m === "ToggleButton";
  return (
    <Group node={node} legend={!inLabel}>
      <Control node={node} />
    </Group>
  );
}
