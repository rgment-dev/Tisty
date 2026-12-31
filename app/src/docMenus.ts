import { open as pick } from "@tauri-apps/plugin-dialog";
import type { PluginDocOption, PluginFolderOption } from "tisty-api";
import { agentsHideChoice } from "./agentsHiding";
import { movedOnceSure } from "./agentsMoving";
import {
  type AgentsAt,
  type AgentsStage,
  agentsAt,
  agentsRoot,
  agentsStage,
  agentsState,
  inAgents,
  ofAnother,
} from "./agentsSync";
import type { FolderHere } from "./api/pluginFolders";
import { docBackToLibrary } from "./closing";
import { asLink, asPlain } from "./copying";
import {
  DEEPEST,
  docAway,
  docCopy,
  docExport,
  docFile,
  docLock,
  docPage,
  type Filed,
  type Folded,
  folderAway,
  folderFile,
  type Papers,
} from "./core";
import { deep, destinations } from "./folders";
import { folderWith } from "./folderWith";
import { agentsKeys, BRAINSTORM, hideChoice } from "./hiding";
import { waysOut } from "./leaving";
import { fill, perCount, t } from "./locales";
import { measureChoice, widens } from "./measureMenu";
import { folderPlace, type Place, placeOf, type Rule, rulesOf } from "./places";
import { carriedNow } from "./plugins/calls/blocks/carried";
import { askedAs, type Creating } from "./plugins/calls/documents/creating";
import { rowOf } from "./plugins/calls/interface/rows";
import { folderHides, folderKept } from "./plugins/folders";
import { createsOf, isDiagram } from "./plugins/kept/offered";
import { openPlugins } from "./plugins/kept/opened";
import { plainly } from "./refusal";
import { tongueChoices } from "./tongueMenus";
import { openTrash } from "./trashing";
import type { Choice } from "./ui/Menu";
import { shortcut } from "./ui/macKeys";

export interface Hands {
  papers: Papers;
  showing: string | null;
  newDoc: (folder?: string, pageOf?: string) => void;
  newFrom: (create: Creating, folder?: string) => void;
  bringIn: (folder?: string) => void;
  makeFolderIn: (folder?: string) => void;
  rename: (folder: Folded) => void;
  parcels: {
    takeParcel: () => unknown;
    packUp: (which: string[], named: string) => unknown;
  };
  changed: () => void;
  fail: (problem: unknown) => void;
  failWith: (text: string) => void;
  noted: (text: string) => void;
  open: (doc: string) => void;
  history: (doc: string) => void;
  dropFolder: (folder: Folded) => void;
  dropDoc: (doc: Filed) => void;
  bringBack: (doc: Filed) => void;
  hangIt: (doc: string, pageOf: string) => void;
}

export const NEW_DOC_KEY = shortcut("N");
export const deleteKey = (): string => t("keyDelete");

const byAnother = (doc: Filed) => doc.away && !doc.archived;

const anotherWhy = (doc: Filed): string | null => {
  if (doc.goneWithTask) return t("goneWithTask");
  return byAnother(doc) ? t("folderIsAway") : null;
};

// A choice that does not apply stays in its place and says why, so a menu keeps one shape.
const unless = (h: Hands, choice: Choice, why: string | null): Choice =>
  why === null ? choice : { ...choice, into: undefined, hint: why, onPick: () => h.failWith(why) };

const placeWhy = (place: Place, rule: Rule): string | null => {
  const rules = rulesOf(place);
  if (rules[rule]) return null;
  const code = rules.says?.[rule];
  return code ? plainly({ code }) : t("notHereSaid");
};

const creates = (h: Hands, folder?: string): Choice[] =>
  createsOf(openPlugins()).map((one) => ({
    key: askedAs(one),
    icon: "+",
    label: one.item.title,
    hint: isDiagram(one) ? undefined : one.plugin.name,
    mark: isDiagram(one) ? undefined : one.plugin.name,
    onPick: () => h.newFrom(one, folder),
  }));

const moreToMake = (h: Hands, folder?: string, off: string | null = null): Choice =>
  unless(
    h,
    {
      key: "more",
      icon: "+",
      label: t("moreToMake"),
      into: {
        label: t("moreToMake"),
        choices: [
          ...creates(h, folder),
          { key: "import", icon: "↧", label: t("importDoc"), onPick: () => h.bringIn(folder) },
        ],
      },
    },
    off,
  );

const opening = (choices: Choice[]): Choice[] =>
  choices.map((one, at) => ({ ...one, apart: at > 0 && one.apart }));

const FOLDER_HIDES: Readonly<Record<PluginFolderOption, string>> = {
  "new-doc": "newRule",
  "new-folder": "newFolder",
  import: "agentsMore",
  rename: "rename",
  move: "move",
  pack: "packFolder",
};

// Only of a folder that a plugin keeps: any other has all of it.
const folderWithout = (choices: Choice[]): Choice[] => {
  const gone = new Set(folderHides("agents").map((one) => FOLDER_HIDES[one]));
  return gone.size === 0 ? choices : opening(choices.filter((one) => !gone.has(one.key)));
};

/** Where the shortcut and the button make a new document: in no folder while Agents is open, as it takes none. */
export const newDocAt = (here: string | null | undefined, papers: Papers): string | undefined =>
  inAgents(here, papers.folders) ? undefined : (here ?? undefined);

const newDocChoice = (h: Hands, folder: string | undefined): Choice => ({
  key: "newDoc",
  icon: "+",
  label: t("newDoc"),
  keys: NEW_DOC_KEY,
  onPick: () => h.newDoc(folder),
});

const ruleChoices = (h: Hands, at: string | undefined): Choice[] => {
  const folder = h.papers.folders.find((one) => one.id === at);
  if (!folder?.rules || !folderKept("agents")) return [];
  return [
    {
      key: "newRule",
      icon: "+",
      label: t("agentsNewRule"),
      off: folder.away,
      onPick: () => h.newDoc(folder.id),
    },
  ];
};

export const hereChoices = (h: Hands, folder?: string): Choice[] => {
  if (folderPlace(folder, h.papers) === "agents") {
    const rules = folderWithout(ruleChoices(h, folder));
    // A document made while Agents is open goes in no folder, and so does all else where no rule can be made.
    return rules.length > 0 ? [...rules, newDocChoice(h, undefined)] : hereChoices(h);
  }
  return [
    newDocChoice(h, folder),
    { key: "newFolder", icon: "+", label: t("newFolder"), onPick: () => h.makeFolderIn(folder) },
    ...creates(h, folder),
    {
      key: "import",
      icon: "↧",
      label: t("importDoc"),
      apart: true,
      onPick: () => h.bringIn(folder),
    },
    { key: "unpack", icon: "↧", label: t("unpackIt"), onPick: () => h.parcels.takeParcel() },
    {
      key: "packAll",
      icon: "⇪",
      label: t("packAll"),
      apart: true,
      onPick: () => h.parcels.packUp([], "tisty"),
    },
    ...(h.papers.trashed
      ? [
          {
            key: "trash",
            icon: "⌫",
            label: fill("trashOpen", String(h.papers.trashed)),
            apart: true,
            onPick: openTrash,
          },
        ]
      : []),
  ];
};

/// Whether Agents syncs lives with this computer, so its own menu asks before it opens.
export const stageFor = (
  folder: Folded,
  papers: Papers,
  then: (stage: AgentsStage | null, at: AgentsAt | null) => void,
) => {
  const root = agentsRoot(papers.folders)?.id ?? null;
  if (root !== folder.id && !inAgents(folder.id, papers.folders)) return then(null, null);
  // Unknown counts as syncing: stopping twice is harmless, hiding a folder that writes is not.
  agentsState()
    .then((state) => then(agentsStage(root, state), agentsAt(folder, papers.folders, state)))
    .catch(() => then("syncs", null));
};

const awayChoice = (folder: Folded, h: Hands): Choice => ({
  // Only the folder that was shelved answers for itself; one below it comes back with it.
  key: "away",
  icon: folder.archived ? "▢" : "▣",
  label: folder.archived ? t("bringBack") : t("putAway"),
  off: folder.away && !folder.archived,
  onPick: () => folderAway(folder.id, !folder.archived).then(h.changed).catch(h.fail),
});

const dropChoice = (folder: Folded, h: Hands): Choice => ({
  key: "drop",
  icon: "✕",
  label: t("deleteSome"),
  keys: deleteKey(),
  off: folder.away,
  danger: true,
  onPick: () => h.dropFolder(folder),
});

// Inside Agents a folder's name says which assistant it writes to, so nothing there renames, moves or adds folders.
const agentsFolderChoices = (folder: Folded, h: Hands, stage: AgentsStage | null): Choice[] => {
  if (ofAnother(folder)) return [agentsHideChoice([folder.id], stage, h, folder.away)];
  return [
    ...ruleChoices(h, folder.id),
    agentsHideChoice([folder.id], stage, h, folder.away),
    ...(folder.archived ? [awayChoice(folder, h)] : []),
    { ...dropChoice(folder, h), apart: true },
  ];
};

const filesUnder = (folder: string, papers: Papers): string[] => {
  const tree = new Set([folder]);
  for (let grew = true; grew; ) {
    grew = false;
    for (const one of papers.folders) {
      if (one.parent && tree.has(one.parent) && !tree.has(one.id)) {
        tree.add(one.id);
        grew = true;
      }
    }
  }
  return papers.docs
    .filter((one) => !one.pageOf && !one.away && one.folder && tree.has(one.folder))
    .map((one) => one.file);
};

/// On Agents itself only hiding; an unknown stage counts as syncing.
export const folderChoices = (
  folder: Folded,
  h: Hands,
  stage: AgentsStage | null = null,
  shown: FolderHere | null = null,
): Choice[] => {
  if (agentsRoot(h.papers.folders)?.id === folder.id)
    return folderWithout([{ ...agentsHideChoice(agentsKeys(folder.id), stage, h), apart: false }]);
  if (inAgents(folder.id, h.papers.folders))
    return folderWithout(agentsFolderChoices(folder, h, stage));
  const shelved = folder.away ? t("inArchiveSaid") : null;
  const full = deep(h.papers.folders, folder.id) >= DEEPEST ? t("tooDeepSaid") : null;
  const files = filesUnder(folder.id, h.papers);
  return [
    unless(h, newDocChoice(h, folder.id), shelved),
    unless(
      h,
      {
        key: "newFolder",
        icon: "+",
        label: t("newFolder"),
        onPick: () => h.makeFolderIn(folder.id),
      },
      shelved ?? full,
    ),
    moreToMake(h, folder.id, shelved),
    unless(
      h,
      {
        key: "rename",
        icon: "✎",
        label: t("rename"),
        keys: "F2",
        apart: true,
        onPick: () => h.rename(folder),
      },
      shelved,
    ),
    unless(
      h,
      {
        key: "move",
        icon: "⇢",
        label: t("moveTo"),
        into: {
          label: t("moveHere"),
          choices: destinations(
            h.papers.folders,
            folder.id,
            (parent) =>
              movedOnceSure("folder", folder.id, parent, () =>
                folderFile(folder.id, parent).then(h.changed),
              ).catch(h.fail),
            folder,
          ),
        },
      },
      shelved,
    ),
    ...(shown ? folderWith(shown, h).map((one) => unless(h, one, shelved)) : []),
    unless(
      h,
      {
        key: "packFolder",
        icon: "⇪",
        label: t("packFolder"),
        onPick: () => h.parcels.packUp(files, folder.name),
      },
      files.length ? null : t("folderEmptySaid"),
    ),
    { ...hideChoice(folder.id, folder.away), apart: true },
    { ...awayChoice(folder, h), apart: false },
    dropChoice(folder, h),
  ];
};

const moveChoice = (doc: Filed, h: Hands, place: Place, intoAgents: boolean): Choice => {
  const own: Choice = {
    key: "ownDoc",
    icon: "⇤",
    label: t("ownDoc"),
    onPick: () => docPage(doc.id).then(h.changed).catch(h.fail),
  };
  const books = h.papers.docs.filter(
    (one) => one.id !== doc.id && !one.pageOf && !one.away && !one.locked,
  );
  const asPage: Choice = unless(
    h,
    {
      key: "pageOf",
      icon: "⇥",
      label: t("asPageOf"),
      into: {
        label: t("pageOfWhich"),
        choices: books
          .filter((one) => rulesOf(placeOf(one, h.papers)).pages)
          .map((one) => ({
            key: one.id,
            icon: "▤",
            label: one.title || t("untitledDoc"),
            onPick: () => h.hangIt(doc.id, one.id),
          })),
      },
    },
    doc.locked
      ? t("lockedSaid")
      : h.papers.docs.some((one) => one.pageOf === doc.id)
        ? t("holdsPages")
        : null,
  );
  const into = doc.pageOf
    ? [own]
    : [
        ...destinations(
          h.papers.folders,
          doc.folder,
          (folder) =>
            movedOnceSure("doc", doc.id, folder, () =>
              docFile(doc.id, folder).then(h.changed),
            ).catch(h.fail),
          undefined,
          intoAgents,
        ),
        { ...asPage, apart: true },
      ];
  return unless(
    h,
    { key: "move", icon: "⇢", label: t("moveTo"), into: { label: t("moveHere"), choices: into } },
    anotherWhy(doc) ?? placeWhy(place, "moves"),
  );
};

// Duplicating makes a copy too, so it heads the copies and the menu keeps room for the rest.
const copyChoice = (doc: Filed, h: Hands, place: Place): Choice => ({
  key: "copyAs",
  icon: "⌘",
  label: t("copyAs"),
  apart: true,
  into: {
    label: t("copyAs"),
    choices: [
      unless(
        h,
        {
          key: "copy",
          icon: "⧉",
          label: t("duplicate"),
          onPick: () =>
            docCopy(doc.id)
              .then((made) => {
                h.changed();
                if (!doc.away) h.open(made.id);
              })
              .catch(h.fail),
        },
        ofAnother(h.papers.folders.find((one) => one.id === doc.folder))
          ? t("notHereSaid")
          : placeWhy(place, "copies"),
      ),
      {
        apart: true,
        key: "asPlain",
        icon: "⌘",
        label: t("copyPlain"),
        onPick: () =>
          asPlain(doc.file)
            .then(() => h.noted(t("copied")))
            .catch(h.fail),
      },
      {
        key: "asLink",
        icon: "↗",
        label: t("copyLink"),
        onPick: () =>
          asLink(doc.file)
            .then(() => h.noted(t("linkCopied")))
            .catch(h.fail),
      },
    ],
  },
});

const takenOut = (doc: Filed, h: Hands) => () =>
  pick({ directory: true })
    .then((at) => (typeof at === "string" ? docExport(doc.file, at) : null))
    .then((took) => {
      if (took === null) return;
      if (took.missed > 0) {
        h.failWith(perCount("takenShorter", took.missed));
        return;
      }
      if (took.left > 0) {
        h.failWith(perCount("takenLesser", took.left));
        return;
      }
      h.noted(took.files ? fill("takenOut", String(took.files)) : t("takenOutAlone"));
    })
    .catch(h.fail);

// PDF, HTML and Word are drawn from the open page, so they wait until it is open and say so.
const exportChoice = (doc: Filed, h: Hands): Choice => ({
  key: "exportAs",
  icon: "⇩",
  label: t("exportAs"),
  into: {
    label: t("exportAs"),
    choices: [
      { key: "takeOut", icon: "⇪", label: t("takeOut"), onPick: takenOut(doc, h) },
      {
        key: "packIt",
        icon: "⇪",
        label: t("packIt"),
        onPick: () => h.parcels.packUp([doc.file], doc.title || doc.file),
      },
      ...waysOut(false).map((one) =>
        unless(h, one, h.showing === doc.file ? null : t("openToExport")),
      ),
    ],
  },
});

const languagesChoice = (doc: Filed, h: Hands, place: Place): Choice => {
  const all = tongueChoices(doc, h);
  return unless(
    h,
    {
      key: "languages",
      icon: "◌",
      label: t("languagesOf"),
      into: {
        label: t("languagesOf"),
        choices: all.map((one) =>
          unless(h, { ...one, off: false }, one.off ? t("notHereSaid") : null),
        ),
      },
    },
    placeWhy(place, "copies"),
  );
};

const awayWhy = (doc: Filed, place: Place): string | null => {
  const why = anotherWhy(doc);
  if (why) return why;
  return doc.archived ? null : placeWhy(place, "goes");
};

const dropWhy = (doc: Filed, place: Place): string | null => {
  if (doc.locked) return t("lockedSaid");
  return anotherWhy(doc) ?? placeWhy(place, "goes");
};

const everyChoice = (doc: Filed, h: Hands, place: Place, intoAgents: boolean): Choice[] => [
  unless(
    h,
    { key: "newPage", icon: "+", label: t("newPage"), onPick: () => h.newDoc(undefined, doc.id) },
    doc.away
      ? t("inArchiveSaid")
      : doc.pageOf
        ? t("pageOfPage")
        : (placeWhy(place, "pages") ?? (doc.locked ? t("lockedSaid") : null)),
  ),
  moveChoice(doc, h, place, intoAgents),
  copyChoice(doc, h, place),
  exportChoice(doc, h),
  languagesChoice(doc, h, place),
  measureChoice(doc),
  {
    key: "history",
    icon: "↺",
    label: t("earlierList"),
    onPick: () => h.history(doc.file),
  },
  unless(
    h,
    {
      key: "lock",
      icon: doc.locked ? "◉" : "○",
      label: doc.locked ? t("unlockIt") : t("lockIt"),
      apart: true,
      onPick: () => docLock(doc.id, !doc.locked).then(h.changed).catch(h.fail),
    },
    anotherWhy(doc) ?? (doc.pageOf ? t("pageOfPage") : null),
  ),
  unless(
    h,
    {
      // Only the folder comes back for what it put away, and its own mark is what it recovers.
      key: "away",
      icon: doc.archived || doc.goneWithTask ? "▢" : "▣",
      label: doc.goneWithTask ? t("backToLibrary") : doc.archived ? t("bringBack") : t("putAway"),
      onPick: () => {
        if (doc.goneWithTask) return docBackToLibrary(doc.file).then(h.changed).catch(h.fail);
        if (doc.archived) return h.bringBack(doc);
        docAway(doc.id, true).then(h.changed).catch(h.fail);
      },
    },
    doc.goneWithTask ? null : awayWhy(doc, place),
  ),
  unless(
    h,
    {
      key: "drop",
      icon: "✕",
      label: t("deleteIt"),
      keys: deleteKey(),
      danger: true,
      onPick: () => h.dropDoc(doc),
    },
    dropWhy(doc, place),
  ),
];

// Drawn by a plugin, Ideas and the diary show only what they take; with none, their menu is that of any document.
const OWN_MENUS: Partial<Record<Place, Set<string>>> = {
  ideas: new Set(["history", "away", "drop"]),
  diary: new Set(["copyAs", "exportAs", "history", "away"]),
};

// Another computer's agent file is read, moved and taken out here; what it says and whether it stands is that computer's.
const OF_ANOTHER = new Set(["move", "copyAs", "takeOut", "history"]);

// An agent reads its one file as it stands: a page, a language, a second copy or a printed form of it reaches no agent.
const FOR_AGENTS = new Set(["move", "copyAs", "history", "away", "drop"]);

const forAgents = (all: Choice[], doc: Filed): Choice[] =>
  all.flatMap((one): Choice[] => {
    if (one.key === "copyAs" && one.into) {
      const copies = opening(one.into.choices.filter((each) => each.key !== "copy"));
      return [{ ...one, into: { ...one.into, choices: copies } }];
    }
    if (one.key === "exportAs")
      return (one.into?.choices ?? []).filter((each) => each.key === "takeOut");
    // A lock set before can still be lifted.
    if (one.key === "lock") return doc.locked ? [one] : [];
    return FOR_AGENTS.has(one.key) ? [one] : [];
  });

const MAKES_ANOTHER = new Set(["newPage", "copy", "translate"]);

// Ideas, the diary and a common document left in Agents keep all they had but what would make another one there.
const alone = (all: Choice[]): Choice[] =>
  opening(
    all.flatMap((one): Choice[] => {
      if (MAKES_ANOTHER.has(one.key)) return [];
      if (!one.into || (one.key !== "copyAs" && one.key !== "languages")) return [one];
      const choices = alone(one.into.choices);
      return choices.length > 0 ? [{ ...one, into: { ...one.into, choices } }] : [];
    }),
  );

const HIDES: Readonly<Record<PluginDocOption, string>> = {
  "new-page": "newPage",
  move: "move",
  duplicate: "copy",
  languages: "languages",
  width: "measure",
};

const without = (all: Choice[], hides: readonly PluginDocOption[]): Choice[] => {
  if (hides.length === 0) return all;
  const gone = new Set(hides.map((one) => HIDES[one]));
  const left = (choices: Choice[]) => opening(choices.filter((one) => !gone.has(one.key)));
  return left(all).map((one) =>
    one.key === "copyAs" && one.into
      ? { ...one, into: { ...one.into, choices: left(one.into.choices) } }
      : one,
  );
};

export interface OfAgents {
  /** In Agents and no agent's file: it offers what any other does, but makes nothing beside it. */
  readonly common?: boolean;
  /** An agent's file, wherever it stands: the only one that may go into Agents. */
  readonly file?: boolean;
}

export const docChoices = (
  doc: Filed,
  h: Hands,
  board = false,
  { common = false, file = false }: OfAgents = {},
  hides: readonly PluginDocOption[] = [],
): Choice[] => without(choicesOf(doc, h, board, common, file), common ? [] : hides);

const choicesOf = (
  doc: Filed,
  h: Hands,
  board: boolean,
  common: boolean,
  file: boolean,
): Choice[] => {
  const place = board ? "ideas" : common ? "plain" : placeOf(doc, h.papers);
  const every = everyChoice(doc, h, place, file || place === "agents").filter(
    (one) => one.key !== "measure" || widens(place),
  );
  const single = common || place === "ideas" || place === "diary";
  const all = place === "agents" ? forAgents(every, doc) : single ? alone(every) : every;
  if (!common && ofAnother(h.papers.folders.find((one) => one.id === doc.folder)))
    return all.filter((one) => OF_ANOTHER.has(one.key));
  const own = carriedNow(place) ? OWN_MENUS[place] : undefined;
  if (!own) return all;
  const kept = all
    // A lock set while no plugin drew it can still be lifted.
    .filter((one) => own.has(one.key) || (one.key === "lock" && doc.locked))
    .map((one, at) => ({ ...one, apart: at > 0 && one.apart }));
  return board && rowOf("ideas")
    ? [
        ...kept.filter((one) => one.key !== "drop"),
        hideChoice(BRAINSTORM),
        ...kept.filter((one) => one.key === "drop"),
      ]
    : kept;
};
