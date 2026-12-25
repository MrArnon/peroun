import { useId, useRef } from "react";
import type { Scope } from "../api";
import { MenuLayer } from "../parts/MenuLayer";
import { useMenu } from "../parts/useMenu";
import { INSTALL_SCOPES, progress } from "./text";

type Props = {
  name: string;
  folderChosen: boolean;
  pending: boolean;
  onInstall: (scope: Scope, from: HTMLButtonElement | null) => void;
};

export function InstallMenu({ name, folderChosen, pending, onInstall }: Props) {
  const layer = useRef<HTMLDivElement>(null);
  const hintId = useId();
  const label = pending ? progress("install", name) : `Install ${name}`;
  const items = INSTALL_SCOPES.map((s) => ({
    ...s,
    disabled: s.scope !== "user" && !folderChosen,
  }));
  const m = useMenu(items, (item) => onInstall(item.scope, m.button.current), {
    area: layer,
    preventScroll: true,
  });
  const { open, button } = m;

  return (
    <span className="ext-menu">
      <button
        ref={button}
        type="button"
        className="plg-button"
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? m.menuId : undefined}
        aria-disabled={pending || undefined}
        aria-busy={pending || undefined}
        onClick={() => !pending && m.toggle()}
        onKeyDown={(e) => !pending && m.onButtonKey(e)}
      >
        {pending ? progress("install") : "Install"}
        {!pending && <span aria-hidden="true"> ▾</span>}
      </button>
      <MenuLayer
        open={open}
        button={button}
        layer={layer}
        host={button.current?.closest(".plg-panel")}
        onAway={m.dismiss}
        watch={folderChosen}
      >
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
              key={item.scope}
              role="menuitem"
              tabIndex={-1}
              aria-disabled={item.disabled || undefined}
              aria-describedby={item.disabled ? hintId : undefined}
              className="ext-menu-item"
              onClick={() => m.choose(i)}
              onPointerMove={() => i !== m.at && m.setAt(i)}
            >
              {item.label}
            </button>
          ))}
        </div>
        {!folderChosen && (
          <span id={hintId} className="ext-menu-hint">
            Choose a folder first
          </span>
        )}
      </MenuLayer>
    </span>
  );
}
