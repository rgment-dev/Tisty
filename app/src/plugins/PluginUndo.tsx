import { useEffect, useState, useSyncExternalStore } from "react";
import { UNDO_FOR } from "../dropLater";
import { fill, perCount, t } from "../locales";
import { CornerNote, noteTitle, noteWhy } from "../ui/CornerStack";
import { useHosted } from "./host";
import { type Did, letGo, type Notice, undoAll, useUndoing } from "./undoing";

const MOST_SAID = 3;

const SAID: Readonly<Record<Did, Parameters<typeof fill>[0]>> = {
  "file-kept": "pluginDidFileKept",
  "task-changed": "pluginDidTaskChanged",
  "task-closed": "pluginDidTaskClosed",
  "task-reopened": "pluginDidTaskReopened",
  "doc-made": "pluginDidDocMade",
  "doc-changed": "pluginDidDocChanged",
  "doc-moved": "pluginDidDocMoved",
  "doc-archived": "pluginDidDocArchived",
  "folder-made": "pluginDidFolderMade",
};

const onSeen = (change: () => void) => {
  document.addEventListener("visibilitychange", change);
  return () => document.removeEventListener("visibilitychange", change);
};

function One({ notice, name }: Readonly<{ notice: Notice; name: string }>) {
  const { plugin, offers, at, busy, trouble } = notice;
  const [held, setHeld] = useState(false);
  const unseen = useSyncExternalStore(onSeen, () => document.hidden);
  const stays = held || busy || unseen || trouble !== undefined;

  useEffect(() => {
    if (stays) return;
    const timer = setTimeout(() => letGo(plugin), UNDO_FOR);
    return () => clearTimeout(timer);
  }, [plugin, at, stays]);

  const all = offers.flatMap(({ ticket, done }) =>
    done.map((one, nth) => ({ ...one, key: `${ticket} ${nth}` })),
  );
  const last = all.slice(-MOST_SAID).reverse();
  const more = all.length - last.length;
  return (
    <CornerNote
      testid="plugin-undo"
      go={{ label: t("undoIt"), onClick: () => void undoAll(plugin) }}
      later={t("close")}
      onLater={() => letGo(plugin)}
      onHeld={setHeld}
    >
      <span className={noteTitle}>
        {trouble === undefined
          ? perCount("pluginDid", all.length, { name })
          : perCount("pluginDidStays", all.length, { name })}
      </span>
      {trouble !== undefined && <span className={noteWhy}>{trouble}</span>}
      {last.map(({ did, title, key }) => {
        const said = fill(SAID[did], title);
        return (
          <span key={key} title={said} className={`${noteWhy} truncate`}>
            {said}
          </span>
        );
      })}
      {more > 0 && <span className={noteWhy}>{perCount("pluginDidMore", more)}</span>}
    </CornerNote>
  );
}

/** What plugins did that can still be taken back: drawn by Tisty, and answered only by the person. */
export default function PluginUndo() {
  const notices = useUndoing();
  const { plugins } = useHosted();
  return notices.map((one) => (
    <One
      key={one.plugin}
      notice={one}
      name={plugins.find((plugin) => plugin.id === one.plugin)?.name ?? one.plugin}
    />
  ));
}
