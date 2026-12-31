import { t } from "../../locales";
import { useQuiet } from "./whereabouts";

interface Said {
  readonly plugin: string;
  readonly title: string;
  readonly why: string;
  /** What its button says; left out, there is nothing to press. */
  readonly label?: string;
  readonly trouble?: string | null;
  readonly busy?: boolean;
  readonly onGo?: () => void;
}

/** Why something of a plugin is not here, and the button that brings it back. */
export function AwayLine({ plugin, title, why, label, trouble, busy, onGo }: Said) {
  return (
    <div
      role="status"
      data-away={plugin}
      className="flex shrink-0 items-start gap-3 rounded-[10px] border border-hair px-3.5 py-2.5"
    >
      <div className="min-w-0 flex-1">
        <p className="text-[13px] font-semibold text-ink">{title}</p>
        <p className="mt-0.5 text-[11.5px] leading-relaxed text-soft">{why}</p>
        {trouble && <p className="mt-0.5 text-[11.5px] text-urgent">{trouble}</p>}
      </div>
      {onGo && (
        <button
          type="button"
          disabled={busy}
          onClick={onGo}
          className="shrink-0 rounded-md border border-line px-3 py-1.5 text-[12.5px] text-soft hover:bg-hover hover:text-ink disabled:opacity-50"
        >
          {label}
        </button>
      )}
    </div>
  );
}

/** Said only once the wait is long enough to be worth a word. */
export function PluginOpening() {
  if (useQuiet(true)) return null;
  return (
    <p role="status" className="px-3.5 py-2.5 text-[12.5px] text-faint">
      {t("viewOpening")}
    </p>
  );
}
