import { useEffect, useState } from "react";
import type { Kept } from "../api/pluginKeeping";
import { pluginScripts, type ScriptSeen } from "../api/pluginScripts";
import { t } from "../locales";
import PathSaid from "./PathSaid";
import { Group, mild } from "./Rows";
import { plainToSee } from "./unseen";

interface Props {
  readonly id: string;
  readonly kept: Kept;
  readonly working: boolean;
  readonly onPause: (name: string, paused: boolean) => void;
  readonly onTake: (name: string) => void;
}

export const SCRIPT_STATE = {
  ready: "pluginScriptReady",
  paused: "pluginScriptPaused",
  away: "pluginScriptAway",
  "place-missing": "pluginScriptPlaceMissing",
  "distro-missing": "pluginScriptDistroMissing",
  changed: "pluginScriptChanged",
  "no-program": "pluginScriptNoProgram",
  unreadable: "pluginScriptUnreadable",
} as const;

const stateOf = ({ allowed, taken, state }: ScriptSeen) => {
  if (!allowed) return "pluginScriptNotAllowed";
  return taken ? "pluginScriptPlaceTaken" : SCRIPT_STATE[state];
};

// The rest do not run until something else is mended, so there is nothing to pause.
const mayPause = ({ state, allowed }: ScriptSeen) =>
  allowed && (state === "ready" || state === "paused");

/** The scripts the person lets other programs run for one plugin, each with its pause and its way back. */
export default function PluginScripts({ id, kept, working, onPause, onTake }: Props) {
  const [all, setAll] = useState<readonly ScriptSeen[]>([]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: looked at again each time the plugin is
  useEffect(() => {
    let here = true;
    pluginScripts(id)
      .then((found) => here && setAll(found ?? []))
      .catch(() => here && setAll([]));
    return () => {
      here = false;
    };
  }, [id, kept]);

  if (all.length === 0) return null;
  return (
    <>
      <Group as="h4" label={t("pluginScriptsApproved")} />
      <ul data-scripts>
        {all.map((one) => {
          const paused = one.state === "paused";
          const name = plainToSee(one.name);
          return (
            <li
              key={one.name}
              className="flex items-start gap-3 border-b border-hair py-2 text-[11.5px]"
            >
              <span className="min-w-0 flex-1">
                <PathSaid at={one.name} />
                <span className="block text-faint">
                  {[t(stateOf(one)), one.distro && plainToSee(one.distro)]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
                {one.at && (
                  <span className="block text-faint">
                    <PathSaid at={one.at} />
                  </span>
                )}
              </span>
              {mayPause(one) && (
                <button
                  type="button"
                  aria-label={`${t(paused ? "pluginScriptResume" : "pluginScriptPause")}: ${name}`}
                  onClick={() => onPause(one.name, !paused)}
                  disabled={working}
                  className={mild}
                >
                  {t(paused ? "pluginScriptResume" : "pluginScriptPause")}
                </button>
              )}
              <button
                type="button"
                aria-label={`${t("pluginApprovedTake")}: ${name}`}
                onClick={() => onTake(one.name)}
                disabled={working}
                className={mild}
              >
                {t("pluginApprovedTake")}
              </button>
            </li>
          );
        })}
      </ul>
    </>
  );
}
