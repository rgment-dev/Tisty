import type { Panel } from "tisty-editor/read";

type Held = Extract<Panel, { kind: "held" }>;

export default function SharedDetail({ panel }: { readonly panel: Held }) {
  return (
    <div className="basis-full pt-1.5 text-left text-soft">
      {panel.said?.map((one) => (
        <p key={one} className="mb-1">
          {one}
        </p>
      ))}
      {panel.prints && (
        <div className="mb-1">
          <p>{panel.prints.label}</p>
          {panel.prints.rows.map(([who, print]) => (
            <p key={`${who}:${print}`} className="font-mono text-faint">
              {who} · {print}
            </p>
          ))}
        </div>
      )}
      {panel.links?.map((link) => (
        <div key={link.key} className="mb-1 flex items-center gap-2">
          <span className="shrink-0">{link.label}</span>
          <code className="min-w-0 flex-1 truncate font-mono text-faint" title={link.url}>
            {link.url}
          </code>
          <button
            type="button"
            onClick={link.onCopy}
            className="shrink-0 text-accent hover:underline"
          >
            {link.copy}
          </button>
        </div>
      ))}
      {panel.acts && panel.acts.length > 0 && (
        <div className="mt-1.5 flex flex-wrap gap-2">
          {panel.acts.map((act) => (
            <button
              key={act.key}
              type="button"
              disabled={act.off}
              onClick={(e) => act.onPick?.(e.currentTarget)}
              className={`rounded-md border border-line px-2.5 py-1 text-[12.5px] hover:bg-hover disabled:opacity-60 ${act.danger ? "text-hue-red" : "text-ink"}`}
            >
              {act.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
