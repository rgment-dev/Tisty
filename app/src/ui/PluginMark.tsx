import type { Provenance } from "../api/pluginKeeping";
import { t } from "../locales";
import { FROM_WORD } from "../plugins/kept/keeping";
import Glyph from "./Glyph";

interface Props {
  readonly official: boolean;
  readonly from: Provenance;
  /** The seal alone, where everything around already says whose they are. */
  readonly bare?: boolean;
}

/** Beside a plugin's name: that Tisty makes it, that it is in its directory, or that it came from a file. */
export default function PluginMark({ official, from, bare }: Props) {
  if (official)
    return (
      <span
        data-mark="official"
        title={t(FROM_WORD.reviewedToChangeTisty)}
        className={`flex gap-1 text-[10.5px] font-medium text-accent ${bare ? "self-center" : "items-baseline"}`}
      >
        <Glyph name="verified" className={`${bare ? "size-3.5" : "size-3"} self-center`} />
        <span className={bare ? "sr-only" : ""}>{t("pluginOfficial")}</span>
      </span>
    );
  if (from === "loose")
    return (
      <span
        data-mark="unverified"
        title={t("pluginUnverifiedWhy")}
        className="flex items-baseline gap-1 rounded-full border border-hue-amber/40 px-2 text-[10.5px] font-normal text-hue-amber"
      >
        <Glyph name="alert" className="size-3 self-center" />
        {t("pluginUnverified")}
      </span>
    );
  if (from === "listed" || from === "reviewed")
    return (
      <span
        data-mark="verified"
        title={t(from === "reviewed" ? FROM_WORD.reviewed : "pluginVerifiedWhy")}
        className="flex items-baseline gap-1 text-[10.5px] font-medium text-faint"
      >
        <Glyph name="shield" className="size-3 self-center" />
        {t("pluginVerified")}
      </span>
    );
  return null;
}
