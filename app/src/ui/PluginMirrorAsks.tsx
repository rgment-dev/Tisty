import { type ReactNode, useId, useRef, useState } from "react";
import {
  type MirrorAsking,
  type MirrorLeeway,
  type MirrorLetOut,
  pluginMirrorAsks,
  pluginMirrorLets,
} from "../api/pluginMirrors";
import { fill, t } from "../locales";
import { saidPlainly } from "../refusal";

const ASKINGS = {
  each: "pluginMirrorsAskEach",
  first: "pluginMirrorsAskFirst",
  tells: "pluginMirrorsAskTells",
  free: "pluginMirrorsAskFree",
} as const satisfies Record<MirrorAsking, string>;

const LETS = {
  sheet: "pluginMirrorsLetSheet",
  plugin: "pluginMirrorsLetPlugin",
  mirror: "pluginMirrorsLetMirror",
} as const satisfies Record<MirrorLetOut, string>;

function Choice({
  kind,
  group,
  on,
  onTurn,
  children,
}: Readonly<{
  kind: "radio" | "checkbox";
  group: string;
  on: boolean;
  onTurn: (on: boolean) => void;
  children: ReactNode;
}>) {
  return (
    <label className="flex cursor-pointer items-start gap-2 py-0.5 text-ink">
      <input
        type={kind}
        name={group}
        checked={on}
        onChange={(event) => onTurn(event.target.checked)}
        className="mt-0.5 accent-accent"
      />
      <span className="min-w-0 [overflow-wrap:anywhere]">{children}</span>
    </label>
  );
}

interface Props {
  readonly id: string;
  readonly plugin: string;
  readonly mirror: string;
  /** Its folders, as the person reads them. */
  readonly names: string;
  readonly leeway: MirrorLeeway;
}

/** How much one mirror asks the person on this computer, and whose words go out without asking. */
export default function PluginMirrorAsks({ id, plugin, mirror, names, leeway }: Props) {
  const { asking, offers, lets, elsewhere } = leeway;
  const group = useId();
  const saying = useRef(false);
  const [trouble, setTrouble] = useState<string>();
  if (offers.length === 0 && lets.length === 0) return null;
  // The rows are read again once it is said, so nothing here goes ahead of what is kept.
  const say = (how: () => Promise<void>) => {
    if (saying.current) return;
    saying.current = true;
    setTrouble(undefined);
    how()
      .catch((problem) => setTrouble(saidPlainly(problem)))
      .finally(() => {
        saying.current = false;
      });
  };
  const now = t(asking ? ASKINGS[asking] : "pluginMirrorsAskSome");
  const told = offers.length > 0 ? now : t("pluginMirrorsLet");
  return (
    <details className="mt-1">
      <summary aria-label={`${told}: ${names}`} className="cursor-pointer">
        {told}
      </summary>
      {offers.length > 0 && (
        <fieldset className="mt-1">
          <legend className="text-soft">{t("pluginMirrorsAsk")}</legend>
          {offers.map((one) => (
            <Choice
              key={one}
              kind="radio"
              group={group}
              on={one === asking}
              onTurn={() => say(() => pluginMirrorAsks(id, mirror, one))}
            >
              {t(ASKINGS[one])}
            </Choice>
          ))}
        </fieldset>
      )}
      {lets.length > 0 && (
        <fieldset className="mt-2">
          <legend className="text-soft">{t("pluginMirrorsLet")}</legend>
          {lets.map(({ what, on }) => (
            <Choice
              key={what}
              kind="checkbox"
              group={`${group}-${what}`}
              on={on}
              onTurn={(turned) => say(() => pluginMirrorLets(id, mirror, what, turned))}
            >
              {fill(LETS[what], plugin)}
            </Choice>
          ))}
        </fieldset>
      )}
      <p className="mt-1 text-soft">
        {t("pluginMirrorsAskHere")}
        {elsewhere && ` ${t("pluginMirrorsAskElsewhere")}`}
        {lets.length > 0 && ` ${t("pluginMirrorsAskAlways")}`}
      </p>
      {trouble && (
        <p role="alert" className="mt-1 text-urgent">
          {trouble}
        </p>
      )}
    </details>
  );
}
