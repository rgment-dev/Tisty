import { useEffect, useState } from "react";
import { onTold } from "../api/events";
import { type MirrorsStuck, pluginMirrorsStuck } from "../api/pluginMirrors";
import { fill, t } from "../locales";
import { useHosted } from "../plugins/kept/opened";
import { Note } from "./RowNotes";

const WHY = {
  unread: "pluginMirrorsUnread",
  newer: "pluginMirrorsNewer",
  unready: "pluginMirrorsUnready",
  denied: "pluginMirrorsDenied",
  anew: "pluginMirrorsAnew",
} as const satisfies Record<MirrorsStuck["why"], string>;

interface Props {
  /** In the page of one plugin, only what stops its own. */
  readonly of?: string;
}

/** Said over the plugins, as it may stop the folders of all of them. */
export default function PluginMirrorsStuck({ of }: Props) {
  const { plugins } = useHosted();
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
  const some = "plugins" in stuck ? stuck.plugins.filter((one) => !of || one === of) : null;
  if (some?.length === 0) return null;
  const named = (id: string) => plugins.find((one) => one.id === id)?.name ?? id;
  const title = some
    ? fill("pluginMirrorsStuckOf", some.map(named).join(" · "))
    : t("pluginMirrorsStuck");
  return (
    <div role="status" className="my-4">
      <Note kind="warn" title={title}>
        {t(WHY[stuck.why])}
      </Note>
    </div>
  );
}
