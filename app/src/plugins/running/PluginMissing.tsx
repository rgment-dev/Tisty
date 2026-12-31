import { fill } from "../../locales";
import { shutFor } from "../kept/keeping";
import { type Undrawn, useMissing } from "./missing";
import { AwayLine } from "./PluginAway";
import { useGoingBack, wayBack } from "./whereabouts";

interface Props {
  /** Null while somebody draws it, or there is nothing to draw. */
  readonly undrawn: Undrawn | null;
  readonly className?: string;
}

/** Over what is seen as Markdown, why the plugin that would draw it is shut and a way back; nothing without one. */
export default function PluginMissing({ undrawn, className }: Props) {
  const missing = useMissing(undrawn);
  const { trouble, going, goes } = useGoingBack();
  if (!missing) return null;
  const { row, paused } = missing;
  const { label, go } = wayBack(row.id, missing);
  return (
    <div className={className}>
      <AwayLine
        plugin={row.id}
        title={fill("pluginNotOpen", row.name)}
        why={shutFor(row, paused)
          .map(({ why }) => why)
          .join(" ")}
        label={label}
        trouble={trouble}
        busy={going}
        onGo={() => goes(go)}
      />
    </div>
  );
}
