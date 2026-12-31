import { t } from "../../locales";
import type { Undrawn } from "./missing";
import { useWaitsFor } from "./waiting";

/** On the row of what a paused plugin drew. The row's own name says it to who does not see it. */
export default function PausedMark({ undrawn }: { readonly undrawn: Undrawn }) {
  if (!useWaitsFor(undrawn)) return null;
  return (
    <span
      aria-hidden="true"
      data-paused
      title={t("pluginPaused")}
      className="h-[7px] w-[7px] shrink-0 rounded-full bg-hue-amber"
    />
  );
}
