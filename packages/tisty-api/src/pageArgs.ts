// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type {
  BlockAnswer,
  CardThing,
  FolderUnder,
  Hues,
  ItemChange,
  OpenKind,
  SaveKind,
  SettingsSection,
  Table,
  Theme,
  TreeRow,
} from "./pageCards";
import type { SheetParent } from "./shapes";

export interface BlockChangedArgs {
  /** What the block would say, not saved yet. */
  readonly source: string;
}

export interface BlockDecidedArgs {
  /** How it ended. */
  readonly answer: BlockAnswer;
  /** What the fence says from now on. */
  readonly source: string;
}

export interface BlockDrawArgs {
  /** Whether it is drawn for a dark page. */
  readonly dark: boolean;
  /** The language its fence is written in. */
  readonly language: string;
  /** What the fence says. */
  readonly source: string;
  /** The room it has across, in pixels. */
  readonly width: number;
}

export type BlockGetArgs = Record<string, never>;

export interface BlockHoldArgs {
  /** What the window holds and has not saved, or null once nothing is left. */
  readonly source: string | null;
}

export interface BlockOpenArgs {
  /**
   * How many times the person pressed the block, when Tisty is to do what it does with its own
   * drawings: one looks at it large, or opens its words in place while the document is written; two
   * open its window. Without it, the window opens.
   */
  readonly clicks?: number;
}

export interface BlockProposeArgs {
  /** What the fence would say. */
  readonly source: string;
}

export interface BlockResizeArgs {
  /** How tall the block is, in pixels. */
  readonly height: number;
}

export interface BlockSetDrawingArgs {
  /** How the block looks now, as an SVG with its size, or null for nothing to look at. */
  readonly svg: string | null;
}

export interface BlockUpdateArgs {
  /** What the fence says from now on. */
  readonly source: string;
}

export interface CardChangedArgs {
  /** The id of the document the card is over. */
  readonly doc: string;
  /** Whether the person is writing in it now. */
  readonly editing: boolean;
  /** Whether the document is locked or archived, so nothing the card asks to write will be. */
  readonly locked: boolean;
  /**
   * Whether Tisty drew rows of its own right above the card, in a box left open below. The card
   * closes that box: its first box goes with no gap above, nor round corners at its top. Left out,
   * there are none.
   */
  readonly rowsAbove?: boolean;
}

export interface CardCopyPathArgs {
  /** What the path is of. */
  readonly kind: CardThing;
  /** The place of the document whose path is copied, as agents.get tells it in path. */
  readonly path: string;
  /**
   * With the kind place, and only with it: the place, as places.list names it. Then path is the
   * file or the folder in it, by its path from the place, with /, or a dot for the place itself.
   * The plugin has to be allowed to read there, or to bring in from there: one that may not is told
   * the same as when nothing is there.
   */
  readonly place?: string;
}

export interface CardOpenMenuArgs {
  /** What the menu is of. */
  readonly kind: CardThing;
  /** The place of the document the menu is of, as agents.get tells it in path. */
  readonly path: string;
  /** How far from the left of the page it opens, in pixels, such as where the button pressed is. */
  readonly x: number;
  /** How far from the top of the page it opens, in pixels. */
  readonly y: number;
  /**
   * With the kind place, and only with it: the place, as places.list names it. Then path is the
   * file or the folder in it, by its path from the place, with /, or a dot for the place itself.
   * The plugin has to be allowed to read there, or to bring in from there: one that may not is told
   * the same as when nothing is there.
   */
  readonly place?: string;
}

export interface CardResizeArgs {
  /**
   * How tall what the card says is, in pixels. With 0 it takes no room, as when it has nothing to
   * say.
   */
  readonly height: number;
}

export interface CardSetEditingArgs {
  /** Whether the person writes in the document, or only reads it. */
  readonly on: boolean;
}

export interface CommandRunArgs {
  /** The id of the command, as the manifest names it. */
  readonly command: string;
  /**
   * The id of the assistant whose folder it was run on, as agents.setSync takes it. It comes only
   * from an option whose when says assistant in agents.
   */
  readonly agent?: string;
  /** The value of the option the person took in the + of a section of tree.show. */
  readonly choice?: string;
  /**
   * The id of the document it was run on, or of the one the person was reading when they chose it
   * in the palette. It comes only when the plugin may read it.
   */
  readonly doc?: string;
  /** The id of the folder it was run on. It comes only when the plugin may read it. */
  readonly folder?: string;
  /**
   * How many pixels in from the left edge of the page its button lies. It comes only to the window
   * of a block, for a button that opens a menu.
   */
  readonly left?: number;
  /** The id of the list it was run on. It comes only when the plugin may read it. */
  readonly list?: string;
  /** The id of the task it was run on. It comes only when the plugin may read it. */
  readonly task?: string;
  /**
   * The folder it was run on, or the one that holds the document it was run on, as docs.listFolders
   * tells it now. It comes only when the plugin may read it.
   */
  readonly under?: FolderUnder;
  /** The id of the plugin's own view, when it was run on that entry of the sidebar. */
  readonly view?: string;
}

export interface FolderChangedArgs {
  /** The id of the folder the page is of, or null while it is not made yet. */
  readonly folder: string | null;
  /**
   * What to open at: the id the plugin asked the page to open at, one of those its manifest
   * declares in opens. It comes once, and it is null when nothing was asked for.
   */
  readonly open: string | null;
}

export interface LookChangedArgs {
  /** Behind a block at the side. It may let what is under it show. No theme sets it. */
  readonly block: string;
  /**
   * Whether it is dark. The frame wears that color scheme: a page that wears it too shows what is
   * behind it, and one that names none is given a white ground in the dark.
   */
  readonly dark: boolean;
  /** The colors a folder or a list can wear. */
  readonly hues: Hues;
  /** The language Tisty speaks: en, es or fr. */
  readonly language: string;
  /** The shadow of what floats, as CSS writes it. */
  readonly lift: string;
  /** The words written over the accent. No theme sets it. */
  readonly onAccent: string;
  /** The shadow of what rests on the page, as CSS writes it. */
  readonly shade: string;
  /** The colors Tisty wears now. */
  readonly theme: Theme;
  /** The color of what is late. */
  readonly urgent: string;
  /**
   * How large the words around the page are, in pixels: those of its document for a block, those of
   * the window for any other page.
   */
  readonly size?: number;
}

export interface SheetChangedArgs {
  /** The id of the document. */
  readonly doc: string;
  /** The title of the document it is a page of, or null when it is of none the plugin reads. */
  readonly pageOfTitle: string | null;
  /** Its title, or null when it has none. */
  readonly title: string | null;
  /** Today, as the person's computer has it, such as 2026-10-04. */
  readonly today: string;
  /** Whether the plugin may write in it now. */
  readonly writable: boolean;
  /**
   * The day of the entry the person would write now. It comes only on the page of this month of a
   * document of the type of Tisty written by days, and docs.listEntries gives it with that date
   * once it is written. Left out on any other page, and in a type of a plugin.
   */
  readonly current?: string;
  /** The document it is a page of. Left out when it is of none the plugin reads. */
  readonly parent?: SheetParent;
}

export interface SheetHoldArgs {
  /** The whole text as the plugin would write it, or null once nothing is left. */
  readonly text: string | null;
}

export interface TreeShowArgs {
  /** The whole tree, every time: what the last call said and this one does not is gone. */
  readonly rows: readonly TreeRow[];
  /** The id of the tree in the manifest. */
  readonly tree: string;
  /**
   * The id of the folder the rows go in, for a tree whose root is chosen, and only for one: a
   * folder the person has the plugin show, and that it may read.
   */
  readonly folder?: string;
}

export type UiCopyArgs =
  | {
      /** The id of a task the plugin reads, to copy its link. */
      readonly task: string;
      readonly doc?: never;
      readonly text?: never;
      readonly png?: never;
    }
  | {
      /** The id of a document the plugin reads, to copy its link. */
      readonly doc: string;
      readonly task?: never;
      readonly text?: never;
      readonly png?: never;
    }
  | {
      /** Words to copy as plain text, never as HTML and without control characters. */
      readonly text: string;
      readonly task?: never;
      readonly doc?: never;
      readonly png?: never;
    }
  | {
      /** One SVG that says its size, which Tisty paints and copies as a PNG image. */
      readonly png: string;
      readonly task?: never;
      readonly doc?: never;
      readonly text?: never;
    };

export type UiLeaveArgs = Record<string, never>;

export interface UiOpenArgs {
  /** What to open. */
  readonly kind: OpenKind;
  /**
   * Whether the view stands beside what the person has open instead of in its place. It stays while
   * they go from one thing to another, and view.changed tells it which. One at a time: another
   * takes its place, and the person closes it. Only for a view, and for a plugin that asks for 1.1
   * in api.
   */
  readonly beside?: boolean;
  /**
   * The id of the task, of the document, also for its earlier versions, or of the file, as Tisty
   * gives it, or the name of the tag without its #. For page, one of the ids in opens of the
   * manifest, and it may be left out. For view, one of the ids in views of the manifest. Settings
   * takes none.
   */
  readonly id?: string;
  /** Whether to open the folder that holds the file instead of the file. Only for a file. */
  readonly inFolder?: boolean;
  /**
   * A page of the settings of Tisty instead of the plugin's own window. Only for settings, and
   * under the same rule of the click.
   */
  readonly section?: SettingsSection;
}

export interface UiSaveArgs {
  /** What kind of file it is, which is also its ending. */
  readonly kind: SaveKind;
  /**
   * The file as the plugin made it, in base64. Left out, text says it. A gif, a webp and a zip only
   * come so.
   */
  readonly bytes?: string;
  /**
   * The name the dialog comes up with, without its ending. Without it, the title of the document
   * the block is in and its order there, or the plugin's own name in a view.
   */
  readonly name?: string;
  /**
   * What the file says, as sheets of cells, for Tisty to write. An xlsx only comes so, and nothing
   * else does.
   */
  readonly table?: Table;
  /**
   * What the file says. For a png, a jpg or an svg, one SVG that says its size. Left out, bytes
   * says it.
   */
  readonly text?: string;
}

export interface UiSetItemsArgs {
  /** The entries that change, each named once. All of them change, or none. */
  readonly items: readonly ItemChange[];
}

export interface ViewChangedArgs {
  /**
   * The task or the document the person has open now, named as links.getCard takes it. It is left
   * out when nothing is open and when the plugin may not read what is, and it does not say which.
   */
  readonly near?: string;
}
