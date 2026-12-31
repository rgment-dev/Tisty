import { useEffect, useState } from "react";
import { type Listed, pluginsListed } from "../../api/pluginKeeping";
import { pluginsResume } from "../../api/pluginStart";
import { t } from "../../locales";
import { CornerNote, noteTitle, noteWhy } from "../../ui/CornerStack";
import { safeWhy, troubleOf } from "../kept/keeping";
import { useHosted } from "../kept/opened";
import { reopened } from "./health";

const heldIn = ({ safe, plugins }: Listed): Listed["safe"] =>
  safe?.all && plugins.some((one) => one.standing === "safe" && !one.turnedOff) ? safe : null;

/** Tisty opened with every plugin left out: whoever finds their pages as plain text is told why, and brings them back. */
export default function PluginsHeld() {
  const { plugins, loaded } = useHosted();
  const [held, setHeld] = useState<Listed["safe"]>(null);
  const [trouble, setTrouble] = useState<string | null>(null);
  const [seen, setSeen] = useState(false);
  const bare = loaded && plugins.length === 0;

  useEffect(() => {
    if (!bare) return setHeld(null);
    let live = true;
    void pluginsListed()
      .then((listed) => live && setHeld(heldIn(listed)))
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [bare]);

  if (!held || seen) return null;
  const goes = () => {
    setTrouble(null);
    pluginsResume()
      .then(reopened)
      .then(() => setHeld(null))
      .catch((why) => setTrouble(troubleOf(why)));
  };
  return (
    <CornerNote testid="plugins-held" later={t("close")} onLater={() => setSeen(true)}>
      <span className={noteTitle}>{t("pluginsHeld")}</span>
      <span className={noteWhy}>{safeWhy(held)}</span>
      <button
        type="button"
        onClick={goes}
        className="mt-1.5 block rounded-md text-[11.5px] leading-[18px] text-accent hover:underline"
      >
        {t("pluginsResume")}
      </button>
      {trouble && <span className="mt-0.5 block text-[11.5px] text-urgent">{trouble}</span>}
    </CornerNote>
  );
}
