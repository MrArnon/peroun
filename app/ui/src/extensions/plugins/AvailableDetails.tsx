import type { ReactNode } from "react";
import type { AvailablePlugin, ContextCost } from "../api";
import { DetailsFrame } from "../parts/DetailsFrame";
import { tokenCount } from "./text";

type Props = {
  plugin: AvailablePlugin;
  installed: boolean;
  onBack: () => void;
  renderInstall: (plugin: AvailablePlugin) => ReactNode;
};

function Cost({ cost }: { cost: ContextCost | null }) {
  const lines = [
    cost?.everyTurn != null ? `${tokenCount(cost.everyTurn)} every turn` : null,
    cost?.whenInvoked != null ? `${tokenCount(cost.whenInvoked)} when used` : null,
  ].filter((l) => l !== null);
  if (lines.length === 0) return <>Shown after install</>;
  return (
    <>
      {lines.map((l) => (
        <p key={l}>{l}</p>
      ))}
    </>
  );
}

export function AvailableDetails({ plugin: p, installed, onBack, renderInstall }: Props) {
  const meta = [`from ${p.marketplace}`, p.version].filter(Boolean).join(" · ");
  return (
    <DetailsFrame title={p.name} backLabel="Back to plugins" onBack={onBack}>
      <div className="plg-line">
        <p className="plg-muted plg-grow">{meta}</p>
        <span className="plg-end">
          {installed ? (
            <span className="plg-muted" tabIndex={-1} data-installed={p.id}>
              Installed
            </span>
          ) : (
            renderInstall(p)
          )}
        </span>
      </div>
      <p className="plg-text plg-id">{p.id}</p>
      {p.description && <p className="plg-text">{p.description}</p>}
      <dl className="plg-facts">
        <dt>Context cost</dt>
        <dd>
          <Cost cost={p.cost} />
        </dd>
      </dl>
    </DetailsFrame>
  );
}
