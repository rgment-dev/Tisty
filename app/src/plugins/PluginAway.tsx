import { fill, t } from "../locales";
import type { Official } from "./went";
import { CALLED, useGoingBack, useQuiet, useShutting, type Whereabouts } from "./whereabouts";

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

interface Props {
  readonly plugin: Official;
  /** What of the person's stays as it is while it is shut, in the words of the place that says it. */
  readonly rest?: string;
}

function Shut({ plugin, rest }: Props) {
  const shutting = useShutting(plugin);
  const { trouble, going, goes } = useGoingBack();
  if (!shutting) return null;
  const { name = t(CALLED[plugin]), whys, back } = shutting;
  return (
    <AwayLine
      plugin={plugin}
      title={fill("pluginNotOpen", name)}
      why={[...whys, rest].filter(Boolean).join(" ")}
      label={back?.label}
      trouble={trouble}
      busy={going}
      onGo={back ? () => goes(back.go) : undefined}
    />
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

/** What stands where one of Tisty's own would draw and does not: a wait while it opens, or why it is shut and a way back. */
export default function PluginAway({ at, ...props }: Props & { readonly at: Whereabouts }) {
  if (at === "shut") return <Shut {...props} />;
  return at === "opening" ? <PluginOpening /> : null;
}
