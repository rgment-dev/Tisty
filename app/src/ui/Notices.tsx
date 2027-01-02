import { useEffect, useState } from "react";
import { platform } from "tisty-platform";
import { pluginCaptures } from "../api/plugins";
import { type CalendarChoice, keepCalendar, offered } from "../calendaring";
import { type Settings, shortcut } from "../core";
import { fill, t } from "../locales";
import { type CaptureMode, type ModeKey, modesOf, pickedAs } from "../plugins/kept/captures";
import { useHosted } from "../plugins/kept/opened";
import { tipsAgain } from "../tipCalls";
import { QUIET } from "../tipOffer";
import type { Run, Which, Word } from "./Card";
import { Band, Knob, Line, mild, off } from "./Rows";
import ShortcutLine from "./ShortcutLine";
import UrgentLine from "./UrgentLine";
import { held, type Working } from "./working";

interface Props {
  kept: Settings | null;
  amend: (edit: (was: Settings) => Settings) => void;
  keys: string | null;
  setKeys: (keys: string | null) => void;
  busy: Working;
  run: Run;
  tell: (word?: Word) => void;
  remember: (next: Settings, card: Which) => void;
}

export default function Notices({ kept, amend, keys, setKeys, busy, run, tell, remember }: Props) {
  const chosenOff = kept?.quickKeys === "off";
  const { plugins } = useHosted();
  const [modes, setModes] = useState<readonly CaptureMode[]>([]);
  const [modeKeys, setModeKeys] = useState<Readonly<Record<string, string | null>>>({});
  const [touched, setTouched] = useState<ModeKey>();
  useEffect(() => {
    let live = true;
    const read = async () => {
      const all = modesOf(await pluginCaptures()).filter((one) => one.shortcut);
      const taken = await Promise.all(all.map(async ({ key }) => [key, await shortcut(key)]));
      if (!live) return;
      setModeKeys(Object.fromEntries(taken));
      setModes(all);
    };
    read().catch(() => {});
    return () => {
      live = false;
    };
  }, [plugins]);
  const modeWhy = ({ key, title }: CaptureMode, picked: string): string => {
    const now = modeKeys[key];
    if (now) return fill("quickModeOn", now, title);
    return picked === "off" ? fill("quickModeOff", title) : fill("keysTaken", picked);
  };
  return (
    <>
      <Band label={t("quick")} />
      <div className="border-t border-hair">
        <ShortcutLine
          door="task"
          which="quick"
          row="quick"
          why={keys ? fill("quickOn", keys) : t(chosenOff ? "quickOff" : "quickNone")}
          label={t("quickKeys")}
          ready={Boolean(kept)}
          keys={keys}
          chosen={kept?.quickKeys}
          held={held(busy, "quick")}
          run={run}
          tell={tell}
          onKeys={setKeys}
          onChosen={(wanted) => amend((was) => ({ ...was, quickKeys: wanted }))}
        />
        {modes.map((mode, at) => {
          const picked = kept?.modeKeys?.[pickedAs(mode)] ?? "off";
          return (
            <ShortcutLine
              key={mode.key}
              door={mode.key}
              which="modeKeys"
              row={at === 0 ? "modeKeys" : undefined}
              title={mode.title === mode.name ? mode.title : `${mode.title} · ${mode.name}`}
              why={modeWhy(mode, picked)}
              label={fill("quickModeKeys", mode.title)}
              ready={Boolean(kept)}
              keys={modeKeys[mode.key] ?? null}
              beside={Object.values(modeKeys).join()}
              chosen={picked}
              held={held(busy, "modeKeys")}
              hushed={touched !== mode.key}
              run={(...asked) => {
                setTouched(mode.key);
                run(...asked);
              }}
              tell={tell}
              onKeys={(now) => setModeKeys((was) => ({ ...was, [mode.key]: now }))}
              onChosen={(wanted) => {
                setModeKeys((was) => ({ ...was, [mode.key]: wanted === "off" ? null : wanted }));
                amend((was) => ({
                  ...was,
                  modeKeys: { ...was.modeKeys, [pickedAs(mode)]: wanted },
                }));
              }}
            />
          );
        })}
      </div>

      <Band label={t("bandNotices")} />
      <div className="border-t border-hair">
        {kept &&
          (["screen", "chime"] as const).map((channel) => (
            <Line
              key={channel}
              row={channel}
              why={channel === "screen" ? t("noticesWhy") : undefined}
              which={channel}
            >
              <Knob
                on={!kept.quiet.includes(channel)}
                label={t(channel === "screen" ? "noticeScreen" : "noticeChime")}
                disabled={held(busy, channel)}
                onPress={() =>
                  remember(
                    {
                      ...kept,
                      quiet: kept.quiet.includes(channel)
                        ? kept.quiet.filter((one) => one !== channel)
                        : [...kept.quiet, channel],
                    },
                    channel,
                  )
                }
              />
            </Line>
          ))}
        {kept && <UrgentLine kept={kept} held={held(busy, "urgent")} remember={remember} />}
        {kept && (
          <Line row="calendar" why={t("calendarSettingWhy")} which="calendar">
            <select
              aria-label={t("calendarSetting")}
              value={kept.calendar ?? ""}
              disabled={held(busy, "calendar")}
              onChange={(e) => {
                const wanted = (e.target.value || undefined) as CalendarChoice | undefined;
                run("calendar", keepCalendar(wanted), (now) => {
                  amend((was) => ({ ...was, calendar: now ?? undefined }));
                  tell({ card: "calendar", text: t("settingsKept") });
                });
              }}
              className={`rounded-[10px] border border-line bg-bg px-2 py-1 text-[12.5px] ${off}`}
            >
              <option value="">{t("calendarAsk")}</option>
              {offered(platform.abilities.appleCalendar).map((one) => (
                <option key={one.choice} value={one.choice} disabled={one.away}>
                  {t(one.label)}
                </option>
              ))}
            </select>
          </Line>
        )}
      </div>

      <Band label={t("tipsSetting")} />
      <div className="border-t border-hair">
        {kept && (
          <Line row="tips" why={t("tipsSettingWhy")} which="tips">
            <Knob
              on={!kept.quiet.includes(QUIET)}
              label={t("tipsSetting")}
              disabled={held(busy, "tips")}
              onPress={() =>
                remember(
                  {
                    ...kept,
                    quiet: kept.quiet.includes(QUIET)
                      ? kept.quiet.filter((one) => one !== QUIET)
                      : [...kept.quiet, QUIET],
                  },
                  "tips",
                )
              }
            />
          </Line>
        )}
        <Line row="tipsAgain" why={t("tipsAgainWhy")} which="tipsAgain">
          <button
            type="button"
            disabled={held(busy, "tipsAgain")}
            onClick={() =>
              run("tipsAgain", tipsAgain(), () =>
                tell({ card: "tipsAgain", text: t("tipsAgainDone") }),
              )
            }
            className={mild}
          >
            {t("tipsAgainGo")}
          </button>
        </Line>
      </div>
      <p className="mt-2 text-[11.5px] leading-relaxed text-faint">{t("noticesMore")}</p>
    </>
  );
}
