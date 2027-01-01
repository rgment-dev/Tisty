// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type {
  CaptureKeepArgs,
  ClockRangArgs,
  EventsChangedArgs,
  LiveChangedArgs,
  MirrorShapeArgs,
  PermissionsChangedArgs,
  PingArgs,
  PlacesChangedArgs,
  SettingsChangedArgs,
  ShareCheckArgs,
  ShareCreateArgs,
  ShareDeleteArgs,
  ShareRenewArgs,
} from "./args";
import type { Shaped } from "./fileCards";
import type {
  BlockChangedArgs,
  BlockDecidedArgs,
  BlockDrawArgs,
  CardChangedArgs,
  CommandRunArgs,
  FolderChangedArgs,
  LookChangedArgs,
  SheetChangedArgs,
  ViewChangedArgs,
} from "./pageArgs";
import type { CommandDone, Drawing } from "./pageCards";
import type { ShareMade, ShareRenewed, ShareStanding } from "./shapes";

export interface PluginMethods {
  /**
   * Tells the block's page what the person is writing in it, so it draws along. It comes while the
   * words are written in place, and once more with the saved ones when they are left as they were.
   * Permission `ui.blocks` (minimal). Since 1.0.
   */
  "block.changed": { args: BlockChangedArgs; value: null };
  /**
   * Tells the block's window what the person decided on its proposal.  Permission `ui.blocks`
   * (minimal). Since 1.0.
   */
  "block.decided": { args: BlockDecidedArgs; value: null };
  /**
   * Asks the block's picture page for one block as an SVG, for paper, Word, the web, Folio and the
   * document itself. Answered late or in another way, the block leaves as its code. A page that
   * says it cannot draw one is still asked for the next. In the document the picture stands for the
   * block, whose own page opens as the person reaches it and may close once they leave it unused.
   * Permission `ui.blocks` (minimal). Since 1.0.
   */
  "block.draw": { args: BlockDrawArgs; value: Drawing };
  /**
   * Tells the plugin that something changed, here or on another computer. It says how things ended,
   * not each step, and it opens the page out of sight to say it, save to a plugin with views and no
   * commands, trees, awake or sharing of its own, which hears only in the ones open. Read once when
   * a page opens. Of a kind it may not read it hears nothing, and of documents and folders only
   * when one it may read changed. While the page has not answered one, the next ones of its kind
   * are told together. Permission `events.hear` (minimal). Since 1.0.
   */
  "events.changed": { args: EventsChangedArgs; value: null };
  /**
   * Hands the plugin what the person wrote in one of its modes of the quick capture. To answer is
   * to say the words are kept, so answer once they are written. With an error or no answer they
   * stay in the capture and the person may send them again: the same words can come twice, and are
   * never lost. A plugin with no commands has its page opened when the person chooses the mode and
   * closed a minute after its last answer: what is not written by then is lost. Permission
   * `ui.capture` (risky). Since 1.0.
   */
  "capture.keep": { args: CaptureKeepArgs; value: null };
  /**
   * Tells the card over a document of the AGENTS folder to look at it again. It comes when any of
   * these changes, and with the same ones when the words or the files of the document did. The
   * first ones come in the hello of the page, as card. Another document is another page. Permission
   * `ui.cards` (minimal). Since 1.0.
   */
  "card.changed": { args: CardChangedArgs; value: null };
  /**
   * Tells the page of a folder that something it shows may be another now. It comes when the folder
   * is made or goes, when what waits for the person changes, such as a draft, when an assistant is
   * paused or resumed, after each round, when the window gets the focus back, and when the plugin
   * asks for something to open while the page is there. The page reads again what it shows. The
   * page with no window of a plugin with a tree of the folders the person gives it gets it too,
   * with null in both, when one is given to it or taken from it: docs.listFolders says which it
   * shows now. Permission `ui.trees` (minimal). Since 1.0.
   */
  "folder.changed": { args: FolderChangedArgs; value: null };
  /**
   * Runs one of the plugin's commands, which the person chose. Answer when it is done, with null
   * unless it opened a menu. If it fails, Tisty tells the person that the plugin did not do it.
   * When it failed because Tisty refused one of its calls meanwhile, answer with the code and the
   * message of that refusal, and Tisty tells them why in its own words; it shows no words of the
   * plugin. Until then the plugin may open and ask what a click of the person lets it. Permission
   * `ui.commands` (minimal). Since 1.0.
   */
  "command.run": { args: CommandRunArgs; value: CommandDone | null };
  /**
   * Tells the plugin that Tisty changed its colors or its language. The first ones come in the
   * hello a page starts with, in the same shape. No permission. Since 1.0.
   */
  "look.changed": { args: LookChangedArgs; value: null };
  /**
   * Tells the plugin that what the system lets through may have changed. Look again with
   * permissions.check at what it was told it lacked. It comes too when the person lets AI
   * assistants in Tisty or shuts them out, to a plugin that may know it. No permission. Since 1.0.
   */
  "permissions.changed": { args: PermissionsChangedArgs; value: null };
  /**
   * Asks the plugin whether it still answers. Any answer will do. A page that gives none stops, and
   * Tisty tells the person. No permission. Since 1.0.
   */
  ping: { args: PingArgs; value: null };
  /**
   * Tells the plugin that the person changed one of its settings. In whichever window they did.
   * Read them again with settings.get. Permission `settings.own` (minimal). Since 1.0.
   */
  "settings.changed": { args: SettingsChangedArgs; value: null };
  /**
   * Asks the plugin whether a share is still there. It changes nothing. Permission `share.provider`
   * (risky). Since 1.0.
   */
  "share.check": { args: ShareCheckArgs; value: ShareStanding };
  /**
   * Asks the plugin to share a document the person sends through it. It comes once the person picks
   * the plugin in the Share dialog and reads what leaves. Sent again, it brings the share it takes
   * the place of. Permission `share.provider` (risky). Part of it needs `network.fetch` (risky)
   * too. Since 1.0.
   */
  "share.create": { args: ShareCreateArgs; value: ShareMade };
  /**
   * Asks the plugin to stop a share, so its link opens nothing. It is asked even of a plugin that
   * lost its hosts, and then network.fetch answers denied. Answer only once the service stopped it,
   * since Tisty forgets the share: refuse it as busy when you could not. A share the service no
   * longer holds is stopped already: answer as done. Permission `share.provider` (risky). Part of
   * it needs `network.fetch` (risky) too. Since 1.0.
   */
  "share.delete": { args: ShareDeleteArgs; value: null };
  /**
   * Asks the plugin to make a share last longer. The document is not sent again. Permission
   * `share.provider` (risky). Part of it needs `network.fetch` (risky) too. Since 1.0.
   */
  "share.renew": { args: ShareRenewArgs; value: ShareRenewed };
  /**
   * Tells a sheet to look at its document again. It comes when any of these changes, and with the
   * same ones when the document says something else: read it then with docs.get. The first ones
   * come in the hello of the page, as sheet. Permission `ui.sheets` (medium) or `ui.sheets-others`
   * (risky). Since 1.0.
   */
  "sheet.changed": { args: SheetChangedArgs; value: null };
  /**
   * Tells the plugin that a time it asked for has come. With no page open, Tisty opens the one out
   * of sight. What passed while Tisty was closed comes when it opens. One that no page could hear
   * is told again within minutes. Permission `clock.own` (minimal). Since 1.1.
   */
  "clock.rang": { args: ClockRangArgs; value: null };
  /**
   * Brings what the plugin watches, the first time and each time it changes. While the page has not
   * answered one, the next ones are told together, and nothing is missed for being slow. When the
   * page answers one with an error, however late, all of it is told again, whole: after one second,
   * then two, then four, and after that only when something changes. The watch ends when what there
   * is to tell does not fit in one message. No permission. Since 1.1.
   */
  "live.changed": { args: LiveChangedArgs; value: null };
  /**
   * Turns a piece of a file into Markdown, or back. Only of a mirror that says shaped, for a format
   * Tisty does not know. The plugin keeps nothing between two pieces: Tisty cuts, joins and keeps.
   * Permission `mirror.in` (risky) or `mirror.out` (critical) or `mirror.obeyed` (critical) or
   * `mirror.runnable` (critical). Since 1.1.
   */
  "mirror.shape": { args: MirrorShapeArgs; value: Shaped };
  /**
   * Tells the plugin that something may have changed in a folder the person gave it. It never says
   * what: read the place again. files.hear is not enough: it is for folders given for good to be
   * read, so without files.read too nothing is ever told. With no page open, Tisty opens the one
   * out of sight. Many changes come as one, seconds after the last, and a folder that never rests
   * is told minutes apart. It comes once as well each time Tisty starts to listen, since it may
   * have changed before. On a network, on another disk or in a Linux distribution it may take half
   * a minute or more, and one that is not running is left alone. A file where a program keeps
   * passwords or keys is never told of. On Windows the folders above one it listens to cannot be
   * renamed meanwhile. Permission `files.hear` (minimal) and `files.read` (risky). Since 1.1.
   */
  "places.changed": { args: PlacesChangedArgs; value: null };
  /**
   * Tells a view that stands beside what the person has open that they went to another. Only to a
   * view opened with beside, whose hello brings the first one. It comes once for each change the
   * plugin may know of, so going between two things it may not read tells nothing. Knowing which
   * one it is gives no permission to read it. Permission `ui.views` (minimal). Since 1.1.
   */
  "view.changed": { args: ViewChangedArgs; value: null };
}
