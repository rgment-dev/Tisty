// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type {
  BlockGetArgs,
  BlockHoldArgs,
  BlockOpenArgs,
  BlockProposeArgs,
  BlockResizeArgs,
  BlockSetDrawingArgs,
  BlockUpdateArgs,
  CardCopyPathArgs,
  CardOpenMenuArgs,
  CardResizeArgs,
  CardSetEditingArgs,
  SheetHoldArgs,
  TreeShowArgs,
  UiCopyArgs,
  UiLeaveArgs,
  UiOpenArgs,
  UiSaveArgs,
  UiSetItemsArgs,
} from "./pageArgs";
import type { BlockSaid } from "./pageCards";
import type { Answered } from "./shapes";

export interface PageMethods {
  /**
   * Gives the block this page draws, or this window works on. In its window it says the words the
   * window last knew: those it opened with, those written from it, or those block.update was
   * refused over as changed. A change made in the document meanwhile is learnt from that refusal.
   * The next block.update goes over the words it gives. Permission `ui.blocks` (minimal). Since
   * 1.0.
   */
  "block.get": { args: BlockGetArgs; value: BlockSaid };
  /**
   * Says the block's window holds words not saved, so Tisty asks before it closes. Tisty asks
   * before the window closes and before it quits. A page that stops holds nothing any more.
   * Permission `ui.blocks` (minimal). Since 1.0.
   * @deprecated Since 1.1: use drafts.hold, with whenClosed as ask, and drafts.drop.
   */
  "block.hold": { args: BlockHoldArgs; value: null };
  /**
   * Opens the block: its window, or what a press on it opens. Once for a click or a key in the
   * block's own frame, within a second. Do not send it for a press on a control of the block's own.
   * Permission `ui.blocks` (minimal). Since 1.0.
   */
  "block.open": { args: BlockOpenArgs; value: null };
  /**
   * Shows the person a change to the block, which Tisty writes once they accept. The answer only
   * says it was heard. What the person decided comes later, as block.decided. Permission
   * `ui.blocks` (minimal). Since 1.0.
   */
  "block.propose": { args: BlockProposeArgs; value: null };
  /**
   * Makes the block as tall as what it draws. Past the limits it stays at them, and a block that
   * keeps growing by itself is held where it got to. Permission `ui.blocks` (minimal). Since 1.0.
   */
  "block.resize": { args: BlockResizeArgs; value: null };
  /**
   * Lends Tisty the drawing, so the person can look at it large among the page's pictures. Tisty
   * keeps the last one, and only as an image. From then on a press on the block while the document
   * is written opens its words in place. Permission `ui.blocks` (minimal). Since 1.0.
   */
  "block.setDrawing": { args: BlockSetDrawingArgs; value: null };
  /**
   * Writes the block in its document, over the words the plugin last knew it by. Those are the ones
   * block.get gave last, or the last ones written from this window. To write over what changed
   * meanwhile, ask block.get first. Permission `blocks.write` (medium). Since 1.0.
   */
  "block.update": { args: BlockUpdateArgs; value: null };
  /**
   * Copies the whole path of one place of the document, for the person to open it. Once for a click
   * or a key in the card, within a second, and never out of the card. Tisty puts the person's own
   * folder where the plugin sees {home}, and the plugin never receives the whole path. Permission
   * `ui.cards` (minimal) and `ui.copy` (medium). Since 1.0.
   */
  "card.copyPath": { args: CardCopyPathArgs; value: null };
  /**
   * Opens Tisty's own menu of one place: of the document, to pause or resume it, or of the plugin,
   * to copy its path, show it in its folder or pause what its mirrors take there. It opens once for
   * a click or a key in the card, within a second, and never out of the card. Tisty draws it, names
   * the place and does what the person chooses. It answers the same whatever they choose, or if
   * there is nothing to choose there. Permission `ui.cards` (minimal). Since 1.0.
   */
  "card.openMenu": { args: CardOpenMenuArgs; value: null };
  /**
   * Says how tall the plugin's card over a document is. Say it once the card is drawn and after
   * each card.changed. A page with no height is one the browser slows down, so measure it there and
   * then, not when it is told of a new size. Tisty keeps the height for each document and opens it
   * so the next time. Permission `ui.cards` (minimal). Since 1.0.
   */
  "card.resize": { args: CardResizeArgs; value: null };
  /**
   * Opens the document under the card for the person to write in it, or leaves it for reading. Once
   * for a click or a key in the card, within a second, and never out of the card. What is written
   * stays with Tisty: the card is told in card.changed whether the person is writing. Permission
   * `ui.cards` (minimal). Since 1.0.
   */
  "card.setEditing": { args: CardSetEditingArgs; value: null };
  /**
   * Says what the sheet holds and has not saved, so Tisty can save it if the page goes. Say it at
   * each change, before its docs.update, and null once nothing is left. If the page goes before
   * that write lands, Tisty makes it, under the same rules; refused, the words wait for the person.
   * In the diary it is refused: its days are changed one by one, so keep what is not saved yet in
   * the plugin's own store. Permission `ui.sheets` (medium) or `ui.sheets-others` (risky). Since
   * 1.0.
   * @deprecated Since 1.1: use drafts.hold and drafts.drop.
   */
  "sheet.hold": { args: SheetHoldArgs; value: null };
  /**
   * Says which rows a folder shows in the sidebar: one of Tisty's own, or one the person has the
   * plugin show. Tisty draws them. The words come from the manifest: only the names of its groups
   * and notes are free. A row that names what the plugin may not read, or what is not under the
   * root, is left out without a word, and a document of the folder that no row names goes at the
   * end, so none is hidden. Tisty keeps the last tree on this computer and shows it when it opens,
   * until the plugin is turned off, removed or updated. One plugin draws a folder at a time:
   * Tisty's own first, and otherwise the first by its id. Permission `ui.trees` (minimal). Part of
   * it needs `ui.commands` (minimal) too. Since 1.0.
   */
  "tree.show": { args: TreeShowArgs; value: null };
  /**
   * Copies the link of a task or a document, a text or an image for the person to paste. Once for a
   * click or a key in the frame that asks, within a second. A link is answered the same whether or
   * not it was copied, so a plugin learns nothing it could not read. Permission `ui.copy` (medium).
   * Since 1.0.
   */
  "ui.copy": { args: UiCopyArgs; value: null };
  /**
   * Goes back where the person was before the plugin's view. As Escape does in Tisty's own views.
   * One that stands beside what the person has open is closed, and what they had open stays. It
   * does nothing out of a view. Permission `ui.views` (minimal). Since 1.0.
   */
  "ui.leave": { args: UiLeaveArgs; value: null };
  /**
   * Opens a task, a document, its earlier versions, a tag, a file, the plugin's own settings, the
   * page of its folder or one of its views in Tisty. It answers the same whether or not there is
   * such a thing, so a plugin learns nothing it could not read. A file, the earlier versions of a
   * document, the plugin's own settings and its views open only right after the person presses
   * something in the page. The earlier versions of a document the plugin does not read open too
   * where it has history.restore, which is enough by itself for them. Permission `ui.open`
   * (minimal) or `history.restore` (medium). Part of it needs `ui.views` (minimal) too. Since 1.0.
   */
  "ui.open": { args: UiOpenArgs; value: null };
  /**
   * Saves a file the plugin made where the person says, in Tisty's own dialog. Once for a click or
   * a key in the frame that asks, within a second. Given text, Tisty paints a png or a jpg from the
   * SVG, at twice its size where that fits and a jpg on white; an svg is saved without what it
   * could run or fetch. Given bytes, Tisty checks that the file is of the kind it says and brings
   * nothing that runs before it asks the person where, and does not answer for what it says. Given
   * a table, Tisty writes the file, where no words are ever read as a formula. The dialog names the
   * plugin. The plugin is never told where it was saved. Permission `ui.save` (medium). Since 1.0.
   */
  "ui.save": { args: UiSaveArgs; value: Answered };
  /**
   * Shows, hides, disables, marks or counts the plugin's own entries. Only what its manifest
   * declares, and never the name of an entry nor its reason, which come from the manifest. It lasts
   * while the plugin is on, so a plugin says it again when it starts. What is in a block's window
   * changes from the page of that window and only there: each window has its own. Permission
   * `ui.bars` (minimal) or `ui.views` (minimal) or `ui.sheets` (medium) or `ui.sheets-others`
   * (risky). Part of it needs `ui.blocks` (minimal) and `ui.commands` (minimal) too. Since 1.0.
   */
  "ui.setItems": { args: UiSetItemsArgs; value: null };
}
