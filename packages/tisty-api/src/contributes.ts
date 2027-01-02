import type { ThemeToken } from "./look";
import type { Filter } from "./shapes";
// What a plugin adds to the window, as its manifest declares it and Tisty checked it.
// Where an option goes: the menu of a document, a task, a folder or a list, or that of the plugin's own entry in the
// sidebar. It goes last there, under the plugin's name, and only where the plugin may read what the menu opened on.
// "block" is the header of the window of its blocks, which Tisty draws: up to three buttons, the last one the main one.
export type BarPlace = "doc" | "task" | "folder" | "list" | "view" | "block";

// What must hold for an option to show; Tisty judges it and the plugin is not asked. `kinds` are "doc", "diary", "ideas"
// or the plugin's own, and with `locked` goes only on a document. `archived` goes on a document, a folder or a list.
// A locked or archived document is read only with docs.locked, and a private one, as the diary is at first, only with
// docs.private: without it, an option for them never shows.
// `agents` goes only on a folder: "root" for AGENTS itself, "assistant" for the folder of one in this computer and those in
// it. `syncs` goes only beside it and says whether AGENTS, or that assistant, is kept in sync now; an assistant has one
// only while AGENTS syncs. Before the person brings anything to AGENTS, no option for its root shows.
export interface BarWhen {
  readonly kinds?: readonly string[];
  readonly locked?: boolean;
  readonly archived?: boolean;
  readonly agents?: "root" | "assistant";
  readonly syncs?: boolean;
  // Only on a document: what it has to be.
  readonly filter?: Omit<Filter, "folder" | "parent" | "head">;
  // Only on a document or a folder. "chosen": that it is in a folder the person has the plugin show. "root", only on a
  // folder: that it is in no other. "told", only on a folder: that it is one of those the plugin said for this option in
  // `folders` of `ui.setItems`, and in none until it says them.
  readonly folder?: "chosen" | "root" | "told";
  // Only on a document or a folder, for a plugin that asks for mirror.out or mirror.in: "kept" when some of what it keeps
  // in step there is not paused, and "paused" when all of it is.
  readonly mirror?: "kept" | "paused";
}

export interface PluginCommand {
  readonly id: string;
  readonly title: string;
}

// Who draws the header of a view: Tisty, with its title and the name of the plugin, or its own page. With "own" Tisty
// keeps only the strip on top that moves the window, 44 px high, and says at its right end which plugin shows the view,
// unless it is one of Tisty's own.
export type ViewHeader = "tisty" | "own";

// What stands over a view while it opens. "tisty" is what any view has: Tisty's own wait, seen only past 300 ms and until
// the page has read what it asked for. With "own" the page paints its own from the start. With "until-asked" Tisty covers
// the view from the start until its page has asked for all of `ahead`, so it paints itself first and then asks.
export type ViewOpening = "tisty" | "own" | "until-asked";

// The reads a view may have made ahead: none needs an id the manifest cannot know.
export type AheadMethod =
  | "tasks.list"
  | "tasks.listLists"
  | "docs.list"
  | "docs.listFolders"
  | "links.getNetwork"
  | "store.get"
  | "store.list"
  | "settings.get"
  | "sync.check"
  | "agents.check"
  | "agents.list"
  | "agents.getWaiting"
  | "agents.getMeters";

// A read Tisty makes while the page still loads. The page asks for it as for any other, with the same arguments, and gets
// that answer. It is made only while the person allows its permission, and let go when the page has not asked within 10 s.
export interface PluginAhead {
  readonly method: AheadMethod;
  // Left out when it takes none. Tisty adds `near` to `links.getNetwork` when it told the page one.
  readonly args?: Readonly<Record<string, unknown>>;
}

export interface PluginView {
  readonly id: string;
  readonly title: string;
  readonly icon: string;
  readonly entry: string;
  // Left out, "tisty".
  readonly header?: ViewHeader;
  // Up to three, each method once.
  readonly ahead?: readonly PluginAhead[];
  // Left out, "tisty". "until-asked" needs `ahead`.
  readonly opening?: ViewOpening;
}

export interface PluginBarItem {
  readonly id: string;
  // In "block", `{document}` stands for the name of the document: Tisty writes it, and the plugin is never told. The
  // button that names it is the one that saves, and Ctrl+S or ⌘S runs it while the keys are out of the page.
  // In "folder", `{name}` stands for the name of the folder, or of the assistant with "assistant" in `when.agents`. Tisty
  // writes it, and the plugin is never told.
  readonly title: string;
  readonly where: BarPlace;
  // One of `commands`, told to the main page. In "block" it is not declared there: only the page of that window is told.
  // Left out, only in "block", the title is no button but words under the name of the window, shown while they are active.
  readonly command?: string;
  // Only in "block": the button opens a menu, drawn by the page of the window at its top edge, `left` pixels in. The page
  // answers the command when the menu closes, with `{ back: true }` for the keys to go back to the button.
  // It hears the keys on its whole window: on a Mac a page cannot give a row the focus before the person touches it.
  readonly menu?: boolean;
  // One of the icons a view takes; without it, a puzzle piece.
  readonly icon?: string;
  readonly when?: BarWhen;
  // Why it cannot be chosen, said while the plugin has it disabled with `ui.setItems`.
  readonly reason?: string;
}

export interface PluginBlock {
  // The fence it goes in: the plugin's id, a colon and a name. Tisty's own `mermaid` goes to one Tisty reviewed.
  readonly language: string;
  readonly title: string;
  readonly entry: string;
  // A page of its own where the block is worked on at length and written back to its fence.
  readonly window?: string;
  readonly picture?: string;
  readonly starter?: string;
}

export interface PluginChoice {
  readonly id: string;
  readonly title: string;
}

// The person's choices, drawn by Tisty in Settings, Plugins under settings.own; a folder or a list is one of
// Tisty's, by its id, and only a list the plugin reads or writes tasks in. A secret is kept by the system and never told to
// the plugin, which names it in `network.fetch` for Tisty to send in a header, and only to `host`, one of its approved hosts.
export type PluginSetting = {
  readonly id: string;
  readonly title: string;
  readonly hint?: string;
} & (
  | { readonly kind: "toggle"; readonly default: boolean }
  | { readonly kind: "choice"; readonly options: readonly PluginChoice[]; readonly default: string }
  | { readonly kind: "text"; readonly default: string }
  | {
      readonly kind: "number";
      readonly min: number;
      readonly max: number;
      readonly step: number;
      readonly default: number;
    }
  | { readonly kind: "folder" }
  | { readonly kind: "list" }
  | { readonly kind: "secret"; readonly host: string }
);

// A mode of the quick capture, beside Tisty's own, under ui.capture. The window, its keys and the field are Tisty's:
// the plugin hears nothing until the person keeps the words, and then only those kept in its own mode, sent to its main
// page as a `capture.keep` call. `to` tells the person where they go. `most` holds them to that many characters.
// With `shortcut`, Settings lets the person pick the keys that open the capture in this mode; until then it has none.
export interface PluginCapture {
  readonly id: string;
  readonly title: string;
  readonly icon: string;
  readonly hint: string;
  readonly to: string;
  readonly most?: number;
  readonly shortcut?: boolean;
}

// What a plugin may take out of the menu of a document it draws. What keeps the words with the person never goes: copy,
// export, lock, archive, delete, the earlier versions, and seeing it as any other document.
export type PluginDocOption = "new-page" | "move" | "duplicate" | "languages" | "width";

// What stands around a document while the plugin draws it. All of it comes back when the plugin fails, is turned off or
// removed, or the person asks to see the document as Markdown.
export interface PluginAround {
  // The panel at the right of the document. Hidden when left out.
  readonly panel?: "shown" | "hidden";
  // Each option once.
  readonly hides?: readonly PluginDocOption[];
}

// The page that shows the documents of a type: one the plugin declares, under ui.sheets, or one it does not, under the
// risky ui.sheets-others. Each kind is asked for by a permission of its own. The page draws
// the whole document. Tisty always draws who shows it and a way out to the document as any other,
// and opens it so when the plugin may not read it, or write it where the type is not its own.
// `row` gives the type an entry of its own in the sidebar and in the palette, drawn by Tisty while yours is the plugin
// that shows it: pressing it opens the document of that type, made if there is none yet, or today's page of the diary.
// The others of the type go under it, and its number changes with `ui.setItems`.
// `menu` names up to 3 of the plugin's commands for that entry.
export interface PluginSheet extends PluginAround {
  readonly kind: string;
  readonly entry: string;
  readonly row?: PluginRow;
  readonly menu?: readonly string[];
}

export interface PluginRow {
  readonly title: string;
  // One of the icons a view takes.
  readonly icon: string;
}

export interface PluginStart {
  readonly id: string;
  readonly title: string;
  readonly source: string;
}

export interface PluginFolder {
  readonly title: string;
  readonly icon?: string;
  readonly hue?: string;
}

// What a plugin may take out of the menus of a folder it keeps. Hiding, archiving and deleting it never go.
export type PluginFolderOption = "new-doc" | "new-folder" | "import" | "rename" | "move" | "pack";

export interface PluginCreate {
  readonly id: string;
  readonly title: string;
  // Left out, each of its starts is the text of a whole document, under ui.commands.
  readonly language?: string;
  // The icon and the hue are Tisty's own; the contract lists them as folderIcons and folderHues.
  readonly folder?: PluginFolder;
  readonly starts: readonly PluginStart[];
}

// The rows of a folder of Tisty's own in the sidebar, under ui.trees. Tisty draws them as its own; the plugin says which go
// with `tree.show`, naming what is declared here, so every word that may appear there comes with the package. In a note,
// `{name}` stands for the name of an agent or a skill, said with the row. An action runs one of the plugin's commands,
// from the + of a section or from a row of its own, which asks for ui.commands too. They are drawn while
// yours is the plugin the person chose to show the folder.
export interface PluginTree {
  readonly id: string;
  // With "chosen", each folder the person has the plugin show.
  readonly root: "agents" | "chosen";
  // The name, the icon and the hue of the folder, in place of Tisty's own. The contract lists them as folderIcons and
  // folderHues, and what is left out stays as Tisty has it. The hue shows while the folder syncs.
  readonly folder?: PluginFolder;
  // The page that opens with the folder, over the whole view. Tisty keeps the strip on top that moves the window, 44 px
  // high, and says there which plugin shows it, unless it is one of its own. Without it, or when it fails, the folder
  // opens as any other. The row of the folder shows before the folder is made, and opens the page too.
  readonly page?: string;
  // What `ui.open` with `page` may ask it to open at, told in `folder.changed`. Up to ten names of your own.
  readonly opens?: readonly string[];
  // What goes from the menus of the folder and of those in it. Each option once.
  readonly hides?: readonly PluginFolderOption[];
  readonly sections?: readonly PluginTreeSection[];
  readonly states?: readonly PluginTreeState[];
  readonly notes?: readonly PluginChoice[];
  readonly actions?: readonly PluginTreeAction[];
}

export interface PluginTreeSection extends PluginChoice {
  // One of the icons a view takes, before its title; without it, the title alone.
  readonly icon?: string;
}

// The dot of a document: green, hollow amber, amber, red or hollow gray.
export type PluginTone = "ok" | "warns" | "waits" | "failed" | "off";

export interface PluginTreeState extends PluginChoice {
  readonly tone: PluginTone;
}

export interface PluginTreeAction extends PluginChoice {
  readonly command: string;
}

// The reads a card may have made ahead, of the document it is of.
export type CardAheadMethod =
  | "docs.get"
  | "links.getCard"
  | "agents.get"
  | "agents.getChanges"
  | "mirror.list"
  | "reviews.list";

// As `PluginAhead`, but its arguments are never said: Tisty gives the document, as `{ id }`, or as `{ of: { doc: id } }`
// in "mirror.list" and "reviews.list". The page gets that answer when it asks with the same and nothing else. Let go
// after 1 s.
export interface PluginCardAhead {
  readonly method: CardAheadMethod;
}

// A card over the text of each document in a folder Tisty itself knows, under ui.cards, for a plugin that reads that folder.
// Tisty always draws above it what the document is, whose and how it stands, and under the text its own buttons. The rest is the card of the one plugin the person chose to show the folder, under its name.
export interface PluginCard extends PluginAround {
  readonly id: string;
  readonly title: string;
  // With "chosen", over what is in each folder the person has the plugin show. With "type", over each document of `kind`:
  // of a type of the plugin's own by itself, and of any other once the person chooses it.
  readonly root: "agents" | "chosen" | "type";
  // The type it is over, with "type" alone, and then always.
  readonly kind?: string;
  readonly entry: string;
  // Up to three, each method once.
  readonly ahead?: readonly PluginCardAhead[];
  // What the card draws by itself. With "proposal", it says that a change of an assistant waits, and Tisty no longer does.
  readonly shows?: readonly "proposal"[];
  // The document opens to be read, until the card opens it for writing with `card.setEditing`. Left out, it opens for writing.
  readonly reading?: boolean;
}

export interface PluginSettingWords {
  readonly title?: string;
  readonly hint?: string;
  readonly options?: Readonly<Record<string, string>>;
}

export interface PluginCaptureWords {
  readonly title?: string;
  readonly hint?: string;
  readonly to?: string;
}

export interface PluginCreateWords {
  readonly title?: string;
  readonly folder?: string;
  readonly starts?: Readonly<Record<string, string>>;
}

export interface PluginTreeWords {
  // The name of the folder.
  readonly folder?: string;
  readonly sections?: Readonly<Record<string, string>>;
  readonly states?: Readonly<Record<string, string>>;
  readonly notes?: Readonly<Record<string, string>>;
  readonly actions?: Readonly<Record<string, string>>;
}

// What Tisty shows of a plugin in one language, from the package's `locales/<language>.json`.
export interface PluginLocale {
  readonly name?: string;
  readonly description?: string;
  // In place of the manifest's, under the same rules.
  readonly keywords?: readonly string[];
  readonly about?: string;
  // Why it asks for each permission, by its id. One asked for twice adds what narrows it, as in "events.hear event:tasks".
  readonly permissions?: Readonly<Record<string, string>>;
  readonly commands?: Readonly<Record<string, string>>;
  readonly views?: Readonly<Record<string, string>>;
  readonly bars?: Readonly<Record<string, string>>;
  // Why an option is disabled, by the id of the option.
  readonly reasons?: Readonly<Record<string, string>>;
  // Keyed by the block's language, which is how a block is named.
  readonly blocks?: Readonly<Record<string, string>>;
  readonly settings?: Readonly<Record<string, PluginSettingWords>>;
  readonly captures?: Readonly<Record<string, PluginCaptureWords>>;
  readonly create?: Readonly<Record<string, PluginCreateWords>>;
  readonly trees?: Readonly<Record<string, PluginTreeWords>>;
  readonly cards?: Readonly<Record<string, string>>;
  // Keyed by the kind of a type of document the manifest declares. Settings shows it over the kind, never instead of it.
  readonly documents?: Readonly<Record<string, string>>;
  // The title of the row a type has in the sidebar, by its kind.
  readonly sheets?: Readonly<Record<string, string>>;
}

export interface PluginTheme {
  readonly light: Readonly<Partial<Record<ThemeToken, string>>>;
  readonly dark: Readonly<Partial<Record<ThemeToken, string>>>;
}
