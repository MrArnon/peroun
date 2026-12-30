import type { ConfigOption } from "../agent-types";
import { visibleText } from "../changes/visible";
import { useMenu } from "../chat/Composer";
import { Icon } from "../ui/icons";
import "./chat.css";

const detail = (text: string | null) =>
  text && <span className="choice-detail">{visibleText(text)}</span>;

export default function AgentOptions({
  options,
  onChange,
  disabled = false,
}: {
  options: ConfigOption[];
  onChange(configId: string, value: string | boolean): void;
  disabled?: boolean;
}) {
  const { root, shown, close, pillProps, listProps } = useMenu(disabled);

  const pick = (configId: string, value: string | boolean) => {
    close(true);
    onChange(configId, value);
  };

  return (
    <div className="mode-menu" ref={root}>
      <button {...pillProps} type="button" className="mode-pill">
        <span className="choice-value">Options</span>
        <Icon name="chevron-down" />
      </button>
      {shown && (
        <div {...listProps} role="menu" aria-label="Options" className="mode-list agent-options">
          {options.map((o, n) =>
            o.type === "boolean" ? (
              <button
                key={o.id}
                type="button"
                role="menuitemcheckbox"
                aria-checked={o.current}
                tabIndex={-1}
                onClick={() => pick(o.id, !o.current)}
              >
                <Icon name="check" />
                <span className="choice-text">
                  <span>{visibleText(o.name)}</span>
                  {detail(o.description)}
                </span>
              </button>
            ) : (
              // biome-ignore lint/a11y/useSemanticElements: a group of menu items, not a form
              <div key={o.id} role="group" aria-labelledby={`${listProps.id}-${n}`}>
                <div className="options-name" id={`${listProps.id}-${n}`}>
                  {visibleText(o.name)}
                </div>
                {detail(o.description)}
                {o.values.map((v) => (
                  <button
                    key={v.value}
                    type="button"
                    role="menuitemradio"
                    aria-checked={v.value === o.current}
                    tabIndex={-1}
                    onClick={() => (v.value === o.current ? close(true) : pick(o.id, v.value))}
                  >
                    <Icon name="check" />
                    <span className="choice-text">
                      <span>{visibleText(v.name)}</span>
                      {detail(v.description)}
                    </span>
                  </button>
                ))}
              </div>
            ),
          )}
        </div>
      )}
    </div>
  );
}
