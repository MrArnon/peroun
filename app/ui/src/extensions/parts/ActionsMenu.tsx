import { ExtIcon } from "../icons";
import { useMenu } from "./useMenu";

type Item = { label: string; onSelect: () => void; disabled?: boolean };
type Props = { label: string; items: Item[] };

export function ActionsMenu({ label, items }: Props) {
  const m = useMenu(items, (item) => item.onSelect());

  return (
    <span className="ext-menu">
      <button
        ref={m.button}
        type="button"
        className="ext-icon-button"
        aria-label={label}
        title={label}
        aria-haspopup="menu"
        aria-expanded={m.open}
        aria-controls={m.open ? m.menuId : undefined}
        onClick={m.toggle}
        onKeyDown={m.onButtonKey}
      >
        <ExtIcon name="more" />
      </button>
      {m.open && (
        <div
          ref={m.menu}
          id={m.menuId}
          role="menu"
          aria-label={label}
          className="ext-menu-list"
          onKeyDown={m.onMenuKey}
        >
          {items.map((item, i) => (
            <button
              type="button"
              key={item.label}
              role="menuitem"
              tabIndex={-1}
              aria-disabled={item.disabled || undefined}
              className="ext-menu-item"
              onClick={() => m.choose(i)}
              onPointerMove={() => i !== m.at && m.setAt(i)}
            >
              {item.label}
            </button>
          ))}
        </div>
      )}
    </span>
  );
}
