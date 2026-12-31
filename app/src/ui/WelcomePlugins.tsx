import { useEffect, useRef, useState } from "react";
import { syncState } from "../core";
import { COMMUNITY_PLUGINS } from "../featureFlags";
import { perCount, t } from "../locales";
import { OFFICIAL_ICONS } from "../officialIcons";
import { OFFICIAL_WHY } from "../officialWords";
import { meetThem, metHere } from "../plugins/running/met";
import { readWaiting, useWaiting } from "../plugins/running/waiting";
import { askCarried, type Official } from "../plugins/running/went";
import Glyph from "./Glyph";
import Modal from "./Modal";
import PluginsInvite from "./PluginsInvite";
import { Dots } from "./WelcomeAgents";

const FIVE = [
  ["diary", "welcomePluginDiary"],
  ["ideas", "welcomePluginIdeas"],
  ["brainsty", "welcomePluginBrain"],
  ["diagrams", "welcomePluginDiagrams"],
  ["agents", "welcomePluginAgents"],
] as const;

interface Props {
  /** The ones this copy of Tisty brings, the only ones it tells of. */
  readonly carried: readonly Official[];
  /** Where the welcome stands; without it, the step is shown alone to who had already been welcomed. */
  readonly path?: { readonly at: number; readonly steps: readonly string[] };
  readonly onBack?: () => void;
  readonly onNext: () => void;
  /** Given when the welcome is shown again, which can be left at any step and notes nothing as met. */
  readonly onClose?: () => void;
  /** Given when it is shown alone, which invites to more plugins too; the welcome does it in its last step. */
  readonly onExplore?: () => void;
}

export default function WelcomePlugins({
  carried,
  path,
  onBack,
  onNext,
  onClose,
  onExplore,
}: Props) {
  const go = useRef<HTMLButtonElement>(null);
  const waiting = useWaiting();
  const waits = (id: Official) => waiting.some(({ row }) => row.id === id);
  const invites = COMMUNITY_PLUGINS && onExplore;
  const next = () => {
    if (!onClose) meetThem();
    onNext();
  };
  return (
    <Modal
      title={perCount("welcomePlugins", carried.length)}
      first={go}
      uncalled={!path}
      onClose={path ? onClose : next}
      wide={!!invites}
      closable={!!onClose}
    >
      {path && <Dots at={path.at} steps={path.steps} />}
      <p className="mt-3 text-[12.5px] leading-relaxed text-soft">
        {carried.some(waits)
          ? t("welcomePluginsWaits")
          : perCount("welcomePluginsWhy", carried.length)}
        {!path && <span> {t("welcomePluginsSame")}</span>}
      </p>
      <ul className={`flex flex-col ${invites ? "mt-3.5 gap-1.5" : "mt-5 gap-3"}`}>
        {FIVE.filter(([id]) => carried.includes(id)).map(([id, name]) => (
          <li key={name} className="flex items-start gap-2.5">
            <Glyph name={OFFICIAL_ICONS[id]} className="mt-0.5 h-4 w-4 shrink-0 text-soft" />
            <span className="min-w-0">
              <span className="block text-[13px] font-medium">
                {t(name)}
                {waits(id) && (
                  <span className="ml-2 text-[11.5px] font-semibold text-hue-amber">
                    {t("pluginPaused")}
                  </span>
                )}
              </span>
              <span className="block text-[11.5px] leading-relaxed text-soft">
                {t(OFFICIAL_WHY[id])}
              </span>
            </span>
          </li>
        ))}
      </ul>
      {invites && <PluginsInvite onExplore={invites} />}
      {!COMMUNITY_PLUGINS && (
        <p className="mt-5 text-[11.5px] leading-relaxed text-faint">{t("welcomePluginsMore")}</p>
      )}
      <div className={`${invites ? "mt-3" : "mt-4"} flex items-center text-[11.5px]`}>
        {onBack && (
          <button type="button" onClick={onBack} className="text-faint hover:text-ink">
            {t("welcomeBack")}
          </button>
        )}
        <button
          ref={go}
          type="button"
          data-testid="welcome-plugins-next"
          onClick={next}
          className="ml-auto cursor-pointer rounded-[10px] bg-accent px-3.5 py-2 text-[13px] font-medium text-white hover:opacity-90"
        >
          {t(path ? "welcomeNext" : "gotIt")}
        </button>
      </div>
    </Modal>
  );
}

/** The same step, once, for who answered the welcome before it presented the plugins; a copy with none leaves it due. */
export function MeetPlugins({ onExplore }: { readonly onExplore: () => void }) {
  const [due, setDue] = useState<readonly Official[]>([]);
  useEffect(() => {
    syncState()
      .then((state) => (state.meetsPlugins ? askCarried() : []))
      .then((carried) => (carried.length > 0 ? readWaiting().then(() => carried) : carried))
      // Under a dialog that opened by itself, it waits for the next start: one at a time.
      // Asked while the welcome was open, the answer may come once it has closed.
      .then(
        (carried) => !metHere() && !document.querySelector('[role="dialog"]') && setDue(carried),
      )
      .catch(() => undefined);
  }, []);
  if (due.length === 0) return null;
  const explore = () => {
    meetThem();
    setDue([]);
    onExplore();
  };
  return <WelcomePlugins carried={due} onNext={() => setDue([])} onExplore={explore} />;
}
