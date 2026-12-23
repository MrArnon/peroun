import { memo, useState } from "react";
import { Icon } from "../ui/icons";
import type { ToolItem } from "./group";
import { StatusIcon, ToolCard, type ToolStatus, toolStatus } from "./ToolCard";

export function groupLabel(items: ToolItem[]): string {
  return items.every((t) => t.name === "Read")
    ? `Read ${items.length} files`
    : `${items.length} lookups`;
}

function groupStatus(items: ToolItem[]): ToolStatus {
  const all = items.map(toolStatus);
  if (all.includes("Failed")) return "Failed";
  return all.includes("Running") ? "Running" : "Done";
}

export const ToolGroup = memo(function ToolGroup({ items }: { items: ToolItem[] }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="tool-card tool-group">
      <div className="tool-row">
        <button
          type="button"
          className="tool-toggle"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          <Icon name={open ? "chevron-down" : "chevron-right"} />
          <Icon name="search" />
          {groupLabel(items)}
        </button>
        <StatusIcon status={groupStatus(items)} />
      </div>
      {open && (
        <div className="tool-group-items">
          {items.map((t) => (
            <ToolCard key={t.toolUseId} item={t} />
          ))}
        </div>
      )}
    </div>
  );
});
