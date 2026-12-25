// Option values carry a prefix so a marketplace named like the "all" value cannot collide.
const ALL = "all";
const ONE = "m:";

type Props = {
  value: string | null;
  options: { name: string; count: number }[];
  onChange: (value: string | null) => void;
};

export function MarketplaceFilter({ value, options, onChange }: Props) {
  return (
    <select
      className="plg-select"
      aria-label="Marketplace"
      value={value === null ? ALL : `${ONE}${value}`}
      onChange={(e) => onChange(e.target.value === ALL ? null : e.target.value.slice(ONE.length))}
    >
      <option value={ALL}>All marketplaces</option>
      {options.map((o) => (
        <option key={o.name} value={`${ONE}${o.name}`}>
          {`${o.name} (${o.count.toLocaleString("en-US")})`}
        </option>
      ))}
    </select>
  );
}
