import { useEffect, useState } from "react";
import { onTold } from "../api/events";
import { type MirrorsStuck, pluginMirrorsStuck } from "../api/pluginMirrors";
import { t } from "../locales";
import { Note } from "./RowNotes";

const WHY = {
  unread: "pluginMirrorsUnread",
  newer: "pluginMirrorsNewer",
  before: "pluginMirrorsBefore",
} as const satisfies Record<MirrorsStuck, string>;

/** Said over the plugins, as it stops the folders of all of them. */
export default function PluginMirrorsStuck() {
  const [stuck, setStuck] = useState<MirrorsStuck | null>(null);
  useEffect(() => {
    let here = true;
    const look = () =>
      void pluginMirrorsStuck()
        .then((now) => here && setStuck(now))
        .catch(() => undefined);
    look();
    const heard = onTold("pluginMirrors", look);
    return () => {
      here = false;
      void heard.then((off) => off()).catch(() => undefined);
    };
  }, []);
  if (!stuck) return null;
  return (
    <div role="status" className="my-4">
      <Note kind="warn" title={t("pluginMirrorsStuck")}>
        {t(WHY[stuck])}
      </Note>
    </div>
  );
}
