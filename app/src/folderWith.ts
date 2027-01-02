import type { FolderHere } from "./api/pluginFolders";
import { fill, t } from "./locales";
import { type Pick, pickFolder } from "./plugins/kept/folderWays";
import type { Choice } from "./ui/Menu";

interface Says {
  readonly fail: (problem: unknown) => void;
  readonly failWith: (text: string) => void;
}

/** Who shows a folder, with the one that does marked. Nothing where no plugin can. */
export function folderWith({ offered, way }: FolderHere, says: Says): Choice[] {
  if (offered.length === 0) return [];
  const { above, by, own } = way;
  const picks = (pick: Pick) => () => pickFolder(way.folder, pick).catch(says.fail);
  const choices: Choice[] = [
    ...(above
      ? [
          {
            key: "above",
            label: fill("pluginFolderAs", above.name),
            mark: above.by.name,
            on: !own,
            onPick: picks({ follow: true }),
          },
        ]
      : []),
    {
      key: "tisty",
      label: t("pluginFolderTisty"),
      on: own ? !by : !above,
      onPick: picks({ plugin: null }),
    },
    ...offered.map((one) => ({
      key: `plugin:${one.id}`,
      label: one.name,
      on: own && by?.id === one.id,
      onPick: picks({ plugin: one.id }),
    })),
    ...(own && by?.asleep
      ? [
          {
            key: `plugin:${by.id}`,
            label: fill("pluginFolderOff", by.name),
            hint: fill("pluginFolderAsleep", by.name),
            on: true,
            onPick: () => says.failWith(fill("pluginFolderAsleep", by.name)),
          },
        ]
      : []),
  ];
  return [
    {
      key: "seenWith",
      icon: "◧",
      label: t("pluginFolderWith"),
      into: { label: t("pluginFolderWith"), choices },
    },
  ];
}
