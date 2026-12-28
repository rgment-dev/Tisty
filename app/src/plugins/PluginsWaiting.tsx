import { useEffect, useState } from "react";
import { useDesk } from "../desk";
import { fill, perCount, t } from "../locales";
import { CornerNote, noteTitle, noteWhy } from "../ui/CornerStack";
import { useHosted } from "./host";
import { shutFor } from "./keeping";
import { readWaiting, tellWaits, useWaiting, waitOf, waitsTold } from "./waiting";
import { useGoingBack, wayBack } from "./whereabouts";

/** Says once that some plugins wait for the person, all of them in one note. */
export default function PluginsWaiting() {
  const { plugins, loaded } = useHosted();
  const { setChosen } = useDesk();
  const waiting = useWaiting();
  const [told, setTold] = useState(waitsTold);
  const { trouble, going, goes } = useGoingBack();
  // biome-ignore lint/correctness/useExhaustiveDependencies: each new list of what is open is when one may have stopped waiting
  useEffect(() => {
    if (loaded) void readWaiting();
  }, [plugins, loaded]);

  const [first] = waiting;
  if (!first || waiting.every((one) => told.includes(waitOf(one)))) return null;

  const dismiss = () => {
    tellWaits(waiting);
    setTold(waiting.map(waitOf));
  };
  const alone = waiting.length === 1;
  const back = wayBack(first.row.id, first);
  const go = () => {
    if (alone) return goes(() => back.go().then(dismiss));
    dismiss();
    setChosen({ named: "keeping", tab: "plugins", movedAt: Date.now() });
  };
  const why = alone
    ? shutFor(first.row, first.paused).map((one) => one.why)
    : [waiting.map(({ row }) => row.name).join(" · "), t("pluginsWaitWhy")];
  return (
    <CornerNote
      testid="plugins-waiting"
      go={{ label: alone ? back.label : t("pluginsWaitLook"), onClick: () => !going && go() }}
      later={t("close")}
      onLater={dismiss}
    >
      <span className={noteTitle}>
        {alone ? fill("pluginWaits", first.row.name) : perCount("pluginsWait", waiting.length)}
      </span>
      {why.map((one) => (
        <span key={one} className={noteWhy}>
          {one}
        </span>
      ))}
      {trouble && <span className="mt-0.5 block text-[11.5px] text-urgent">{trouble}</span>}
    </CornerNote>
  );
}
