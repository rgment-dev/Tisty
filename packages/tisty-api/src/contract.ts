// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type {
  AgentChanges,
  AgentCopy,
  AgentDoc,
  AgentMade,
  AgentSessions,
  AgentsImported,
  AgentsMeters,
  AgentsReaders,
  AgentsState,
  AgentsWaiting,
  ListOfAgentDraft,
  ListOfAgentRow,
  ListOfSkillFolder,
  SomeOfAgentLine,
} from "./agentCards";
import type {
  AgentsAddLeadArgs,
  AgentsCheckArgs,
  AgentsCopyRuleArgs,
  AgentsCreateHookArgs,
  AgentsCreateRuleArgs,
  AgentsCreateSkillArgs,
  AgentsGetArgs,
  AgentsGetChangesArgs,
  AgentsGetCopyArgs,
  AgentsGetDiffArgs,
  AgentsGetHookArgs,
  AgentsGetMetersArgs,
  AgentsGetReadersArgs,
  AgentsGetWaitingArgs,
  AgentsKeepArgs,
  AgentsListArgs,
  AgentsListDraftsArgs,
  AgentsListHooksArgs,
  AgentsListSessionsArgs,
  AgentsMoveSkillArgs,
  AgentsOpenImportArgs,
  AgentsPlanSkillArgs,
  AgentsResolveChangeArgs,
  AgentsResolveDraftArgs,
  AgentsResolveShortArgs,
  AgentsRunHookArgs,
  AgentsRunSyncArgs,
  AgentsSetHeaderArgs,
  AgentsSetHereArgs,
  AgentsSetHookArgs,
  AgentsSetHookEntryArgs,
  AgentsSetMeterMarkArgs,
  AgentsSetSyncArgs,
  BlockChangedArgs,
  BlockDecidedArgs,
  BlockDrawArgs,
  BlockGetArgs,
  BlockHoldArgs,
  BlockOpenArgs,
  BlockProposeArgs,
  BlockResizeArgs,
  BlockSetDrawingArgs,
  BlockUpdateArgs,
  CaptureKeepArgs,
  CardChangedArgs,
  CardCopyPathArgs,
  CardOpenMenuArgs,
  CardResizeArgs,
  CardSetEditingArgs,
  CommandRunArgs,
  DocsAddEntryArgs,
  DocsAppendArgs,
  DocsCreateArgs,
  DocsDeleteEntryArgs,
  DocsDrawArgs,
  DocsGetArgs,
  DocsListArgs,
  DocsListBlocksArgs,
  DocsListEntriesArgs,
  DocsListFoldersArgs,
  DocsMoveEntryArgs,
  DocsOpenLinkArgs,
  DocsSearchArgs,
  DocsUnflagArgs,
  DocsUpdateArgs,
  DocsUpdateEntryArgs,
  EventsChangedArgs,
  FolderChangedArgs,
  LinkedAskArgs,
  LinkedCheckArgs,
  LinkedGetArgs,
  LinkedListArgs,
  LinkedProposeArgs,
  LinkedResolveArgs,
  LinksGetCardArgs,
  LinksGetFileArgs,
  LinksGetNetworkArgs,
  LinksGetPreviewArgs,
  LookChangedArgs,
  NetworkFetchArgs,
  NoticesShowArgs,
  PermissionsAskArgs,
  PermissionsChangedArgs,
  PermissionsCheckArgs,
  PingArgs,
  PlatformListWslArgs,
  ProcessesRunArgs,
  SettingsChangedArgs,
  SettingsGetArgs,
  ShareCheckArgs,
  ShareCreateArgs,
  ShareDeleteArgs,
  ShareRenewArgs,
  SheetChangedArgs,
  SheetHoldArgs,
  StoreDeleteArgs,
  StoreGetArgs,
  StoreListArgs,
  StoreSetArgs,
  SyncCheckArgs,
  SyncRunArgs,
  TasksAddNoteArgs,
  TasksCreateArgs,
  TasksGetArgs,
  TasksListArgs,
  TasksListListsArgs,
  TasksListNotesArgs,
  TasksListRecordsArgs,
  TasksSearchArgs,
  TreeShowArgs,
  UiCopyArgs,
  UiLeaveArgs,
  UiOpenArgs,
  UiSaveArgs,
  UiSetItemsArgs,
} from "./args";
import type {
  DocDrawn,
  DocEntries,
  DocRead,
  DocWritten,
  EntryDeleted,
  EntryMoved,
  FileFacts,
  LinkCard,
  ListOfDocCard,
  ListOfFolderCard,
  ListOfListCard,
  ListOfTaskCard,
  ListOfTaskNote,
  ListOfTaskRecord,
  Network,
  NoteWritten,
  Preview,
  SomeOfBlockFound,
  SomeOfDocFound,
  SomeOfTaskFound,
  TaskRead,
  TaskWritten,
} from "./cards";
import type { HookLook, HookTried, ListOfHookListed } from "./hookCards";
import type {
  AbsentData,
  Answered,
  BlockSaid,
  CauseData,
  ChangedData,
  CommandDone,
  Deleted,
  Drawing,
  Fetched,
  FullData,
  InvalidData,
  Lacking,
  LacksData,
  LaterData,
  LinkedApproved,
  LinkedChanged,
  LinkedList,
  LinkedText,
  ListOfKey,
  ListOfLinkedStatus,
  ListOfWslDistro,
  ProcessEnded,
  RoundRun,
  SaidData,
  ShareMade,
  ShareRenewed,
  ShareStanding,
  Shown,
  Stored,
  SyncState,
  UnfitData,
} from "./shapes";

export interface RefusalData {
  readonly absent: AbsentData | SaidData;
  readonly "agents-off": SaidData;
  readonly barred: (LacksData & SaidData) | SaidData;
  readonly behind: SaidData;
  readonly busy: LaterData | SaidData;
  readonly changed: (ChangedData & SaidData) | SaidData;
  readonly denied: LacksData & SaidData;
  readonly failed: SaidData;
  readonly full: FullData | SaidData;
  readonly invalid: (InvalidData & SaidData) | SaidData;
  readonly locked: SaidData;
  readonly malformed: SaidData;
  readonly missing: SaidData;
  readonly "not-running": SaidData;
  readonly stopped: SaidData;
  readonly timeout: SaidData;
  readonly "too-big": SaidData;
  readonly unapproved: SaidData;
  readonly unfit: (CauseData & SaidData) | UnfitData;
  readonly unknown: SaidData;
  readonly unreadable: SaidData;
}

export interface TistyMethods {
  /**
   * Asks the person to put back the line Gemini reads the shared rules through. It writes too the
   * files that waited for that line. Tisty shows the person every document and file that would
   * change, and only their yes does it, for what was shown alone. Once for a click or a key in the
   * view that asks, within a second, or while one of its commands runs; a yes makes room for one
   * more. Permission `agents.write` (critical) and `docs.read` (minimal). Since 1.0.
   */
  "agents.addLead": { args: AgentsAddLeadArgs; value: Answered };
  /**
   * Tells whether Agents is on in this computer, and which assistants it found. It looks inside no
   * folder of an assistant before the person says yes to Agents here. Permission `agents.read`
   * (medium) and `docs.read` (minimal). Since 1.0.
   */
  "agents.check": { args: AgentsCheckArgs; value: AgentsState };
  /**
   * Asks the person to add the words of a shared rule at the end of an assistant's own rule. Tisty
   * shows the person every document and file that would change, and only their yes does it, for
   * what was shown alone. Once for a click or a key in the view that asks, within a second, or
   * while one of its commands runs; a yes makes room for one more. Permission `agents.write`
   * (critical) and `docs.read` (minimal). Since 1.0.
   */
  "agents.copyRule": { args: AgentsCopyRuleArgs; value: AgentMade };
  /**
   * Asks the person to make a hook, or to bring one found in a file of an assistant. A new one
   * starts with a script that lets every call through, and neither runs until it is registered. A
   * new one says its name, event, tools, timeoutSeconds, agents and everyone, and one to bring says
   * its key. With any of them missing, it answers invalid. Once for a click or a key in the view
   * that asks, within a second, or while one of its commands runs; a yes makes room for one more.
   * Permission `agents.hooks` (critical) and `docs.read` (minimal). Since 1.0.
   */
  "agents.createHook": { args: AgentsCreateHookArgs; value: AgentMade };
  /**
   * Asks the person to make an empty rule. Tisty shows the person every document and file that
   * would change, and only their yes does it, for what was shown alone. Once for a click or a key
   * in the view that asks, within a second, or while one of its commands runs; a yes makes room for
   * one more. Permission `agents.write` (critical) and `docs.read` (minimal). Since 1.0.
   */
  "agents.createRule": { args: AgentsCreateRuleArgs; value: AgentMade };
  /**
   * Asks the person to make a skill. It says its name, what it does and whom it is for. With any of
   * them missing, it answers invalid. Tisty shows the person every document and file that would
   * change, and only their yes does it, for what was shown alone. Once for a click or a key in the
   * view that asks, within a second, or while one of its commands runs; a yes makes room for one
   * more. Permission `agents.write` (critical) and `docs.read` (minimal). Since 1.0.
   */
  "agents.createSkill": { args: AgentsCreateSkillArgs; value: AgentMade };
  /**
   * Tells how a document of Agents stands in each file it is written to on this computer. It is
   * null when the document carries nothing of an assistant. What a file outside Tisty says is told
   * by agents.getDiff, and the words that wait for the person only Tisty shows. Permission
   * `agents.read` (medium) and `docs.read` (minimal). Part of it needs `docs.locked` (medium) too.
   * Since 1.0.
   */
  "agents.get": { args: AgentsGetArgs; value: AgentDoc | null };
  /**
   * Gives the words that wait for the person in a document of Agents, beside the ones before. Both
   * are null when nothing waits. A line that holds a password or a key Tisty knows comes veiled, so
   * what it says is known only to the document. Nothing here approves them: agents.resolveChange
   * asks the person. Permission `agents.resolve` (critical) and `docs.read` (minimal). Since 1.0.
   */
  "agents.getChanges": { args: AgentsGetChangesArgs; value: AgentChanges };
  /**
   * Gives the whole text of a file of an assistant, or of a copy kept of it. Nothing with a
   * password or a key Tisty knows is given. A copy remembers the documents its words came from, and
   * docs.read must reach them all. When nobody can tell which, as for one an earlier Tisty kept, or
   * one of them was deleted for good, it takes docs.locked. Such a copy may hold words of a kind
   * plugins are not shown. Permission `agents.resolve` (critical) and `docs.read` (minimal). Part
   * of it needs `docs.locked` (medium) too. Since 1.0.
   */
  "agents.getCopy": { args: AgentsGetCopyArgs; value: AgentCopy };
  /**
   * Compares what a file of an assistant says now with what Tisty would write there. Nothing comes
   * when both agree. There are more when either is longer than the lines compared. Permission
   * `agents.resolve` (critical) and `docs.read` (minimal). Part of it needs `docs.locked` (medium)
   * too. Since 1.0.
   */
  "agents.getDiff": { args: AgentsGetDiffArgs; value: SomeOfAgentLine };
  /**
   * Gives a hook of Tisty whole, with how it stands in each assistant. A distribution that is not
   * running is never started for it. Permission `agents.hooks` (critical) and `docs.read`
   * (minimal). Part of it needs `platform.wsl` (critical) too. Since 1.0.
   */
  "agents.getHook": { args: AgentsGetHookArgs; value: HookLook };
  /**
   * Tells how often each hook and each skill ran in the last month, or in a part of it for the
   * hooks. Only of the ones whose document docs.read reaches. The WSL distributions of a hook come
   * only with platform.wsl. A hook called in the last month with no call counted comes with calls
   * at 0. Nothing before the mark the person put with agents.setMeterMark counts, in any period.
   * The grade, and how long it takes, are of the version that runs now, whatever the period.
   * Permission `agents.read` (medium) and `docs.read` (minimal). Part of it needs `platform.wsl`
   * (critical) too. Since 1.0.
   */
  "agents.getMeters": { args: AgentsGetMetersArgs; value: AgentsMeters };
  /**
   * Asks the person which side stays when a file of an assistant and its document say something
   * else. Tisty shows what would change, and only their yes does it. Where the assistant already
   * had a skill of its own, theirs leaves it and tisty writes over it. A file longer than the lines
   * compared comes in only for a document written to one place alone, and they read all of it
   * first. Once for a click or a key in the view that asks, within a second, or while one of its
   * commands runs; a yes makes room for one more. Permission `agents.resolve` (critical) and
   * `docs.read` (minimal). Since 1.0.
   */
  "agents.keep": { args: AgentsKeepArgs; value: Answered };
  /**
   * Lists the documents of the AGENTS folder that carry something of an assistant. They come in the
   * order the person gave them in the sidebar. A document docs.read does not reach is left out.
   * Permission `agents.read` (medium) and `docs.read` (minimal). Part of it needs `docs.locked`
   * (medium) too. Since 1.0.
   */
  "agents.list": { args: AgentsListArgs; value: ListOfAgentRow };
  /**
   * Lists what the assistants of this computer proposed to make and waits for the person. A draft
   * is no document yet, so agents.list does not tell it. Its words are shown only by Tisty, when
   * the person opens it with agents.resolveDraft. Permission `agents.read` (medium) and `docs.read`
   * (minimal). Since 1.0.
   */
  "agents.listDrafts": { args: AgentsListDraftsArgs; value: ListOfAgentDraft };
  /**
   * Lists the hooks of Tisty, or the ones found in the files of the assistants. One of Tisty whose
   * document docs.read does not reach is left out. Permission `agents.hooks` (critical) and
   * `docs.read` (minimal). Since 1.0.
   */
  "agents.listHooks": { args: AgentsListHooksArgs; value: ListOfHookListed };
  /**
   * Tells which assistants read the skills that are for all, and which skills fall short. It comes
   * empty until the person says yes to Agents on this computer. Permission `agents.read` (medium)
   * and `docs.read` (minimal). Since 1.0.
   */
  "agents.getReaders": { args: AgentsGetReadersArgs; value: AgentsReaders };
  /**
   * Tells which assistants worked on a task. The task has to be one tasks.read reaches. Permission
   * `agents.sessions` (medium) and `tasks.read` (minimal). Since 1.0.
   */
  "agents.listSessions": { args: AgentsListSessionsArgs; value: AgentSessions };
  /**
   * Tells what the assistants have on this computer that could still come into the AGENTS folder.
   * It names the files and says nothing of what they hold. To bring any, agents.openImport.
   * Permission `agents.read` (medium) and `docs.read` (minimal). Since 1.0.
   */
  "agents.getWaiting": { args: AgentsGetWaitingArgs; value: AgentsWaiting };
  /**
   * Asks the person to change whom a skill is for. All its files move at once, or none. The copies
   * in the folders it leaves stay there, and so does a file already in its new place with other
   * words: the person is told of both. Tisty shows the person every document and file that would
   * change, and only their yes does it, for what was shown alone. Once for a click or a key in the
   * view that asks, within a second, or while one of its commands runs; a yes makes room for one
   * more. Permission `agents.write` (critical) and `docs.read` (minimal). Since 1.0.
   */
  "agents.moveSkill": { args: AgentsMoveSkillArgs; value: Answered };
  /**
   * Settles the skills for every assistant that only some of those found here read. To give them,
   * Tisty asks the person once for all of them, with their names and every file that would change,
   * and only their yes does it, for what was shown alone. To leave them, it asks nothing and writes
   * in no file: left says so from then on in agents.getReaders, and no call takes it back, though
   * they can still be given. Once for a click or a key in the view that asks, within a second, or
   * while one of its commands runs; a yes makes room for one more. Permission `agents.write`
   * (critical) and `docs.read` (minimal). Since 1.0.
   */
  "agents.resolveShort": { args: AgentsResolveShortArgs; value: Answered };
  /**
   * Opens the dialog where the person picks which rules, skills and memories of their assistants to
   * bring. The plugin names no file and is told of none: only how many came in. Once for a click or
   * a key in the view that asks, within a second, or while one of its commands runs; a yes makes
   * room for one more. Permission `agents.import` (medium). Since 1.0.
   */
  "agents.openImport": { args: AgentsOpenImportArgs; value: AgentsImported };
  /**
   * Tells the folders a skill would be written to, against where it is now. It writes nothing.
   * Permission `agents.read` (medium) and `docs.read` (minimal). Since 1.0.
   */
  "agents.planSkill": { args: AgentsPlanSkillArgs; value: ListOfSkillFolder };
  /**
   * Opens a draft of an assistant for the person to approve or discard it. Tisty shows all it would
   * make and whom it would be for, and they choose. Approving makes its documents, and none runs or
   * is registered with it. Once for a click or a key in the view that asks, within a second, or
   * while one of its commands runs; a yes makes room for one more. Permission `agents.write`
   * (critical) and `docs.read` (minimal). Since 1.0.
   */
  "agents.resolveDraft": { args: AgentsResolveDraftArgs; value: AgentMade };
  /**
   * Opens what waits in a document of Agents for the person to approve or discard it. Tisty shows
   * the lines and they choose there: no plugin answers for them. A proposal is approved or
   * discarded, and one over a hook can be registered on this computer with the same yes. The rest
   * is approved or left for later. Once for a click or a key in the view that asks, within a
   * second, or while one of its commands runs; a yes makes room for one more. Permission
   * `agents.resolve` (critical) and `docs.read` (minimal). Since 1.0.
   */
  "agents.resolveChange": { args: AgentsResolveChangeArgs; value: Answered };
  /**
   * Asks the person to run a hook once for real, with a sample of what an assistant would send. It
   * registers nothing. They read the script to its end every time, a notice with a button stops it
   * while it runs, and it ends with the call. In a distribution, which starts if it was stopped,
   * what it runs may last until its time is up even so. Once for a click or a key in the view that
   * asks, within a second, or while one of its commands runs; a yes makes room for one more.
   * Permission `agents.hooks` (critical) and `docs.read` (minimal). Part of it needs `platform.wsl`
   * (critical) too. Since 1.0.
   */
  "agents.runHook": { args: AgentsRunHookArgs; value: HookTried };
  /**
   * Looks at the files of the assistants again and writes in them what is missing. It writes only
   * what the person approved before, and changes no switch: what is paused stays paused, and a file
   * the person changed or deleted themselves stays so. Where they have not said yes to Agents on
   * this computer, it opens the first dialog of Agents, and done says that the folder syncs once it
   * closes. A file that changed on both sides, or was left with no document, is asked about in a
   * dialog of Tisty. Once for a click or a key in the view that asks, within a second, or while one
   * of its commands runs; a yes makes room for one more. Permission `agents.write` (critical) and
   * `docs.read` (minimal). Since 1.0.
   */
  "agents.runSync": { args: AgentsRunSyncArgs; value: Answered };
  /**
   * Asks the person whether a rule or a skill applies on this computer. With false the file of a
   * rule stays as it is, and a skill that applied goes with all its documents: the copies nobody
   * changed are deleted, with a backup. Tisty shows the person every document and file that would
   * change, and only their yes does it, for what was shown alone. Once for a click or a key in the
   * view that asks, within a second, or while one of its commands runs; a yes makes room for one
   * more. Permission `agents.write` (critical) and `docs.read` (minimal). Since 1.0.
   */
  "agents.setHere": { args: AgentsSetHereArgs; value: Answered };
  /**
   * Asks the person to change the name of a skill or what it is for, or when a hook runs. What is
   * left out stays as it is, and so does the rest of the document. A header of a skill that is
   * missing or cannot be read is written again with what the call says. A hook goes on running as
   * each computer registered it until the person registers it again. Tisty shows the person the
   * lines and every file that would change, and only their yes does it, for what was shown alone.
   * Once for a click or a key in the view that asks, within a second, or while one of its commands
   * runs; a yes makes room for one more. Permission `agents.write` (critical) and `docs.read`
   * (minimal). Part of it needs `agents.hooks` (critical) too. Since 1.0.
   */
  "agents.setHeader": { args: AgentsSetHeaderArgs; value: Answered };
  /**
   * Asks the person to register a hook in the assistants it names, or to take it out of them. It
   * registers what its document says now. Taken out, the person says whether the entries it was
   * brought from go back. In a distribution, which starts if it was stopped, it does so there. Once
   * for a click or a key in the view that asks, within a second, or while one of its commands runs;
   * a yes makes room for one more. Permission `agents.hooks` (critical) and `docs.read` (minimal).
   * Part of it needs `platform.wsl` (critical) too. Since 1.0.
   */
  "agents.setHook": { args: AgentsSetHookArgs; value: Answered };
  /**
   * Asks the person to take out the entry a hook was brought from, once Tisty runs it, or to put it
   * back. Once for a click or a key in the view that asks, within a second, or while one of its
   * commands runs; a yes makes room for one more. Permission `agents.hooks` (critical) and
   * `docs.read` (minimal). Since 1.0.
   */
  "agents.setHookEntry": { args: AgentsSetHookEntryArgs; value: Answered };
  /**
   * Counts a hook from now on, or all its calls again. It asks for no confirmation. It is a mark of
   * this computer: no call kept is deleted, and it says nothing once 30 days have gone by. Until it
   * is taken away, agents.getMeters counts nothing before it, and neither does Tisty where it warns
   * of a hook. On again, it moves to now. Once for a click or a key in the frame that asks, within
   * a second, or while one of its commands runs. Permission `agents.hooks` (critical) and
   * `docs.read` (minimal). Since 1.0.
   */
  "agents.setMeterMark": { args: AgentsSetMeterMarkArgs; value: Answered };
  /**
   * Pauses the sync with an assistant on this computer, or with all of them, and resumes it. It
   * asks for no confirmation. Pausing touches no file: they stay as they are. Resuming writes what
   * the person approved before, and a file that changed on both sides is left to agents.runSync.
   * Where they have not said yes to Agents on this computer, to resume opens the first dialog of
   * Agents, and done says that it syncs once it closes. Once for a click or a key in the frame that
   * asks, within a second, or while one of its commands runs. Permission `agents.write` (critical)
   * and `docs.read` (minimal). Since 1.0.
   */
  "agents.setSync": { args: AgentsSetSyncArgs; value: Answered };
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
   * Lists the documents the plugin reaches. Up to 500 at a time, oldest first, without their words.
   * A locked or archived one comes only with docs.locked. A folder that is not there, or out of its
   * reach, gives none. Permission `docs.read` (minimal) or `docs.private` (risky). Part of it needs
   * `docs.locked` (medium) too. Since 1.0.
   */
  "docs.list": { args: DocsListArgs; value: ListOfDocCard };
  /**
   * Reads one document the plugin reaches. A locked or archived document is read only with
   * docs.locked. Permission `docs.read` (minimal) or `docs.private` (risky). Part of it needs
   * `docs.locked` (medium) too. Since 1.0.
   */
  "docs.get": { args: DocsGetArgs; value: DocRead };
  /**
   * Lists the entries of one document the plugin reaches. A day in the diary, a note in the sheet
   * of ideas or in a document seen as notes, and in any other what goes from a heading to the next
   * one. The title and the fields at the top are left out. Up to 200 at a time, in the order of the
   * document, and an answer always holds one at least. A locked or archived document is read only
   * with docs.locked. Permission `docs.read` (minimal) or `docs.private` (risky). Part of it needs
   * `docs.locked` (medium) too. Since 1.0.
   */
  "docs.listEntries": { args: DocsListEntriesArgs; value: DocEntries };
  /**
   * Draws entries of one document the plugin reaches. HTML ready to put on the page, to be seen
   * with words.css of the sdk: its pictures from an address of the plugin that Tisty serves as the
   * page shows each, its formulas as MathML and its diagrams drawn, in the light or dark Tisty
   * wears now. Up to 20 entries and 8 million characters at a time, and next brings what did not
   * fit or was not ready in time. A task or a document it cites shows the words written in the
   * document. A sound and a film play in place or are a card that opens them, by the computer, and
   * a page never counts on which element brings them. Put it on the page as it comes: with its
   * elements or their attributes taken out or changed, a sound, a film or the preview of a link may
   * stop working. Only loading may be changed, in a picture, to bring it before it is seen. Each
   * address lasts until the plugin closes. A page shows or plays what is there and learns how large
   * and how long it is, but may not read its bytes. A file on a line of its own is a card, and so
   * is a picture only the cloud holds. In a sentence they are links, and so is a picture from the
   * internet: nothing is asked of it. A link to another document also carries data-glance: kept as
   * it is, Tisty shows a preview of that document when the person rests the pointer on the link,
   * and the page is told nothing of it. A widget is a card too. docs.openLink opens what a card
   * stands for. A note among the words of a day keeps its paper, its color, its tilt and its pin or
   * tape. The headings are left out: docs.listEntries says them. Takes no words of the plugin, only
   * entries. Permission `docs.read` (minimal) or `docs.private` (risky). Part of it needs
   * `docs.locked` (medium) too. Since 1.0.
   */
  "docs.draw": { args: DocsDrawArgs; value: DocDrawn };
  /**
   * Lists the folders the plugin reaches. In the person's order. With docs.private alone, the ones
   * that hold a document of its type. Permission `docs.read` (minimal) or `docs.private` (risky).
   * Since 1.0.
   */
  "docs.listFolders": { args: DocsListFoldersArgs; value: ListOfFolderCard };
  /**
   * Opens one link of a document the plugin reads, by its number. Once for a click or a key in the
   * frame that asks, within a second, or once for a command the person ran while it runs. Tisty
   * reads where the link leads from the document, so the plugin never chooses the address. It opens
   * as it does from the page: a document or a task in Tisty, a file in its program, and an address
   * in the browser. Tisty shows the person the whole address first, unless they wrote it or said to
   * always open that site, and the answer says nothing of what they decide. Permission `docs.read`
   * (minimal) or `docs.private` (risky), and also `ui.open` (minimal). Part of it needs
   * `docs.locked` (medium) too. Since 1.0.
   */
  "docs.openLink": { args: DocsOpenLinkArgs; value: null };
  /**
   * Puts a text in place of all a document says. Only while print names what it says now. Tisty
   * keeps what it said before in its history, and tells the person unless the entry is their own.
   * Permission `docs.write` (medium). Since 1.0.
   */
  "docs.update": { args: DocsUpdateArgs; value: DocWritten };
  /**
   * Adds a text at the end of a document. Tisty keeps what it said before in its history, and tells
   * the person unless the entry is their own. Permission `docs.write` (medium). Since 1.0.
   */
  "docs.append": { args: DocsAppendArgs; value: DocWritten };
  /**
   * Adds an entry to a type, the way that type is written. Under today for a type written by days,
   * or one more for a type written by entries. It is the person's own word when they pressed or
   * typed in the sheet of the plugin they chose for that type right before, once for each write, or
   * when its words are the ones they wrote in the quick capture; otherwise it is the plugin's, and
   * in the diary its words go under the minute and the plugin's name. An idea or a note holds up to
   * 140 characters. Permission `docs.write` (medium). Since 1.0.
   */
  "docs.addEntry": { args: DocsAddEntryArgs; value: DocWritten };
  /**
   * Creates a document in a folder the plugin reaches, or loose. Loose is only for a plugin that
   * reaches every document: one kept to a folder has to name it. Tisty tells the person. Permission
   * `docs.write` (medium). Since 1.0.
   */
  "docs.create": { args: DocsCreateArgs; value: DocWritten };
  /**
   * Lifts the mark an assistant left on an idea. The words stay as they are. Permission
   * `docs.write` (medium). Since 1.0.
   */
  "docs.unflag": { args: DocsUnflagArgs; value: DocWritten };
  /**
   * Moves an entry from a document written by entries, such as the ideas, or shown as notes, to a
   * task, another document or the diary. It is written there first and taken off here next, so it
   * may be in both places, never in none: removed says which. A task also needs tasks.write, and is
   * the person's. It is the person's own word on the terms docs.addEntry says. In a task, its words
   * are read as Tisty reads the ones a person captures: a date, a tag or the name of a list there
   * is becomes the task's. Permission `docs.write` (medium). Part of it needs `tasks.write`
   * (medium) too. Since 1.0.
   */
  "docs.moveEntry": { args: DocsMoveEntryArgs; value: EntryMoved };
  /**
   * Puts other words in one entry of a document, or in one piece of it. In any document
   * docs.listEntries reads, the diary too. A whole entry keeps its heading and its notes, which go
   * after the words; the words of others in it go with the ones it had. A note keeps its day, its
   * colour and its side. Once for each click or key in the sheet of the plugin, within a second.
   * Tisty keeps what the document said before in its history. It is the person's own word on the
   * terms docs.addEntry says. Permission `docs.write` (medium). Since 1.0.
   */
  "docs.updateEntry": { args: DocsUpdateEntryArgs; value: DocWritten };
  /**
   * Asks the person to take one entry out of a document, or one piece of it. Tisty shows the person
   * the lines that would go, and only their yes takes them out. A whole entry goes with its
   * heading, and a day with the last of its pieces, unless keepNotes leaves its notes. Once for a
   * click or a key in the sheet of the plugin, within a second. Tisty keeps what the document said
   * before in its history. Permission `docs.write` (medium). Since 1.0.
   */
  "docs.deleteEntry": { args: DocsDeleteEntryArgs; value: EntryDeleted };
  /**
   * Searches the documents the plugin reads, best match first. It looks in titles and words with
   * Tisty's own search, and never says that something out of reach matched. A locked or archived
   * document is found only with docs.locked. Permission `docs.read` (minimal) or `docs.private`
   * (risky). Part of it needs `docs.locked` (medium) too. Since 1.0.
   */
  "docs.search": { args: DocsSearchArgs; value: SomeOfDocFound };
  /**
   * Finds the plugin's own blocks in the documents it reads. The mermaid and mmd blocks are the
   * plugin's own only while it draws them. An archived document is never looked at, and a locked
   * one only with docs.locked. Permission `docs.read` (minimal) or `docs.private` (risky), and also
   * `ui.blocks` (minimal). Part of it needs `docs.locked` (medium) too. Since 1.0.
   */
  "docs.listBlocks": { args: DocsListBlocksArgs; value: SomeOfBlockFound };
  /**
   * Asks the person for files outside Tisty the manifest names, and waits for their answer. Once
   * for a click or a key in the view that asks, within a second, or while one of its commands runs;
   * a yes makes room for one more. It answers at once when there is nothing left to ask. A no
   * stands until Tisty opens again, and so does a name the person left out or took back. The plugin
   * learns which names it may use, never where they are. Permission `linked.status` (medium) or
   * `linked.read` (critical) or `linked.write` (critical) or `linked.resolve` (critical). Since
   * 1.0.
   */
  "linked.ask": { args: LinkedAskArgs; value: LinkedApproved };
  /**
   * Tells how the files the plugin wrote outside Tisty stand. It never says a word, a size or a
   * print of what the file holds now. A file the person no longer approves is left out. Permission
   * `linked.status` (medium) or `linked.read` (critical) or `linked.write` (critical) or
   * `linked.resolve` (critical). Since 1.0.
   */
  "linked.check": { args: LinkedCheckArgs; value: ListOfLinkedStatus };
  /**
   * Reads a file outside Tisty the person approved. It is judged on the file as it stands then, not
   * on an earlier list. Permission `linked.read` (critical). Since 1.0.
   */
  "linked.get": { args: LinkedGetArgs; value: LinkedText };
  /**
   * Lists the files outside Tisty the person approved for the plugin on this computer. It follows
   * no link. A name the system keeps from Tisty comes in barred, and with nothing left to list the
   * call is refused instead. Permission `linked.read` (critical). Since 1.0.
   */
  "linked.list": { args: LinkedListArgs; value: LinkedList };
  /**
   * Asks the person to write documents into files outside Tisty, or to take away files the plugin
   * wrote. Tisty works out the bytes and shows what changes; the plugin learns only how each file
   * ended. All go in one question, where the person may leave out any of them, and one that cannot
   * be written stops no other. One alone that cannot be asked for is refused as a call; one that
   * was ends as done, declined or failed, and its item tells why. It is asked for as linked.ask is.
   * A change the person said no to is not asked for again, and after three noes in a row nothing is
   * until Tisty opens again: both are answered as declined. Permission `linked.write` (critical).
   * Part of it needs `docs.read` (minimal) too. Since 1.0.
   */
  "linked.propose": { args: LinkedProposeArgs; value: LinkedChanged };
  /**
   * Asks the person to settle files the plugin wrote that moved outside Tisty. They are asked for,
   * and end, as those of linked.propose. To write the document over the file again, propose it.
   * Leaving a file as it is, with neither, asks nothing. Permission `linked.resolve` (critical).
   * Part of it needs `docs.read` (minimal) and `docs.write` (medium) too. Since 1.0.
   */
  "linked.resolve": { args: LinkedResolveArgs; value: LinkedChanged };
  /**
   * Reads the links between the tasks and the documents the plugin reaches. With the tags and the
   * files beside them. It is null while Tisty has not read the links yet. Permission `links.read`
   * (minimal). Since 1.0.
   */
  "links.getNetwork": { args: LinksGetNetworkArgs; value: Network | null };
  /**
   * Reads what is beside one task or document. It names only what the plugin reaches. It is null
   * for a tag or a file, and while Tisty has not read the links yet. Permission `links.read`
   * (minimal). Since 1.0.
   */
  "links.getCard": { args: LinksGetCardArgs; value: LinkCard | null };
  /**
   * Reads the size of a file beside something the plugin reaches.  Permission `links.read`
   * (minimal). Since 1.0.
   */
  "links.getFile": { args: LinksGetFileArgs; value: FileFacts };
  /**
   * Reads a small picture of a file beside something the plugin reaches. Tisty draws it anew from
   * the picture, and never hands over the file. It is null for what is no picture, for one Tisty
   * cannot draw anew, as an SVG or an AVIF, and for a file that is not on this computer. One that
   * only the cloud holds is brought down when the page is in sight and the person pressed in it in
   * the last second, one for each press; if it takes longer than the call, a later one finds it
   * here. Permission `links.read` (minimal). Since 1.0.
   */
  "links.getPreview": { args: LinksGetPreviewArgs; value: Preview | null };
  /**
   * Copies the whole path of one place of the document, for the person to open it. Once for a click
   * or a key in the card, within a second, and never out of the card. Tisty puts the person's own
   * folder where the plugin sees {home}, and the plugin never receives the whole path. Permission
   * `ui.cards` (minimal) and `ui.copy` (medium). Since 1.0.
   */
  "card.copyPath": { args: CardCopyPathArgs; value: null };
  /**
   * Opens Tisty's own menu of one place of the document, to pause or resume it. It opens once for a
   * click or a key in the card, within a second, and never out of the card. Tisty draws it, names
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
   * Sends a request to a host the person approved. Tisty sends it, since a frame reaches nothing by
   * itself. A redirect is followed only to another approved host, and with a secret only to its
   * own: to any other, the answer is the redirect itself, with its location. One that fails may
   * have reached the host all the same, so think before sending it again. Permission
   * `network.fetch` (risky). Since 1.0.
   */
  "network.fetch": { args: NetworkFetchArgs; value: Fetched };
  /**
   * Shows a notice of the system under the plugin's own name. None goes out while the person writes
   * in focus mode. A newer one of the plugin takes the place of the last. Permission `notices.show`
   * (medium). Part of it needs `ui.open` (minimal) and `ui.views` (minimal) too. Since 1.0.
   */
  "notices.show": { args: NoticesShowArgs; value: Shown };
  /**
   * Has Tisty ask the person for what a method lacks, and answers with what it lacks after that. In
   * a dialog of Tisty's own. Once for a click or a key in the view that asks, within a second, or
   * while one of its commands runs; a yes makes room for one more. Each thing is asked for once
   * until Tisty opens again. Past the limit, or when what lacks can never be given or is the
   * notices the person turned off, it asks nothing and answers what lacks. No permission. Since
   * 1.0.
   */
  "permissions.ask": { args: PermissionsAskArgs; value: Lacking };
  /**
   * Tells what a method would lack if it were called now. With it an option can be left out, or
   * explained before it is offered. It brings up no question. No permission. Since 1.0.
   */
  "permissions.check": { args: PermissionsCheckArgs; value: Lacking };
  /**
   * Lists every Linux the person has on Windows. It reads what is registered and what runs, and
   * starts none. Permission `platform.wsl` (critical). Since 1.0.
   */
  "platform.listWsl": { args: PlatformListWslArgs; value: ListOfWslDistro };
  /**
   * Asks the person to run a script once on this computer. They read it whole every time, and a yes
   * is never remembered. It reads no input and runs in an empty folder of its own. When it ends, or
   * the plugin or Tisty does, Tisty ends what it started too, but for what steps out on purpose.
   * Permission `processes.run` (critical). Since 1.0.
   */
  "processes.run": { args: ProcessesRunArgs; value: ProcessEnded };
  /**
   * Reads what the person chose for this plugin. Every setting its manifest names, each with its
   * default where nothing was chosen. What each may be is told by its kind in the manifest: true or
   * false for a toggle, a text for a choice or a text, a number for a number, the id of a folder or
   * a list, or null with none. Of a secret, only true or false: whether there is one for its host.
   * Only the person writes them. When one changes, Tisty calls the plugin with settings.changed.
   * Permission `settings.own` (minimal). Since 1.0.
   */
  "settings.get": { args: SettingsGetArgs; value: Readonly<Record<string, unknown>> };
  /**
   * Says what the sheet holds and has not saved, so Tisty can save it if the page goes. Say it at
   * each change, before its docs.update, and null once nothing is left. If the page goes before
   * that write lands, Tisty makes it, under the same rules; refused, the words wait for the person.
   * In the diary it is refused: its days are changed one by one, so keep what is not saved yet in
   * the plugin's own store. Permission `ui.sheets` (medium) or `ui.sheets-others` (risky). Since
   * 1.0.
   */
  "sheet.hold": { args: SheetHoldArgs; value: null };
  /**
   * Reads what the plugin kept under a name. What a plugin keeps is its own, stays on this computer
   * and leaves with the plugin. Permission `store.own` (minimal). Since 1.0.
   */
  "store.get": { args: StoreGetArgs; value: Stored };
  /**
   * Keeps something under a name, in place of what was there. It is never synced to the person's
   * other computers, so a plugin has to work with nothing kept. Permission `store.own` (minimal).
   * Since 1.0.
   */
  "store.set": { args: StoreSetArgs; value: null };
  /**
   * Lets go of what the plugin kept under a name. Every other name stays as it is. Permission
   * `store.own` (minimal). Since 1.0.
   */
  "store.delete": { args: StoreDeleteArgs; value: Deleted };
  /**
   * Lists the names the plugin kept something under. In alphabetical order. Permission `store.own`
   * (minimal). Since 1.0.
   */
  "store.list": { args: StoreListArgs; value: ListOfKey };
  /**
   * Tells how this computer syncs and when it last did. It never tells where, with whom or under
   * which account. Permission `sync.read` (medium). Since 1.0.
   */
  "sync.check": { args: SyncCheckArgs; value: SyncState };
  /**
   * Sets out a round of sync, both ways, as one of Tisty's own. Only while a command of the plugin
   * runs or its view is in front, and only when Tisty itself would sync. One held back or with
   * nothing to sync through does not count for the day. Permission `sync.run` (risky). Since 1.0.
   */
  "sync.run": { args: SyncRunArgs; value: RoundRun };
  /**
   * Lists the tasks the plugin reaches. Up to 500 at a time, oldest first. One that was dropped, or
   * put out of sight, is never told. A list that is not there, or out of its reach, gives none.
   * Permission `tasks.read` (minimal). Since 1.0.
   */
  "tasks.list": { args: TasksListArgs; value: ListOfTaskCard };
  /**
   * Reads one task whole: its description, its steps and its page. An open one or a done one.
   * Permission `tasks.read` (minimal). Part of it needs `docs.read` (minimal) too. Since 1.0.
   */
  "tasks.get": { args: TasksGetArgs; value: TaskRead };
  /**
   * Lists the lists of tasks the plugin reaches. In the person's order. Permission `tasks.read`
   * (minimal). Since 1.0.
   */
  "tasks.listLists": { args: TasksListListsArgs; value: ListOfListCard };
  /**
   * Creates a task of the person's in a list the plugin reaches. From then on the plugin only
   * leaves notes on it, as on any other of theirs. A plugin kept to one list has to name it. Tisty
   * writes it as this computer's agent, signed by the plugin, and tells the person. With a source
   * that has a task already, open or done, it writes nothing and gives that one back; one the
   * person deleted or dropped is not made again. Where two computers make it before either syncs,
   * Tisty may keep only one, or leave both: called again with the same source, it gives back one
   * that stands. Permission `tasks.write` (medium). Since 1.0.
   */
  "tasks.create": { args: TasksCreateArgs; value: TaskWritten };
  /**
   * Leaves a note in a task's journal. Also on a task of the person's. Tisty writes it as this
   * computer's agent and tells the person. Permission `tasks.write` (medium). Since 1.0.
   */
  "tasks.addNote": { args: TasksAddNoteArgs; value: NoteWritten };
  /**
   * Lists the notes in a task's journal. Newest first, each cut past 10,000 characters. A secret
   * Tisty knows by its shape comes cut out. Permission `tasks.journal` (medium) and `tasks.read`
   * (minimal). Since 1.0.
   */
  "tasks.listNotes": { args: TasksListNotesArgs; value: ListOfTaskNote };
  /**
   * Lists the pull requests, issues and pending items filed on a task. Each comes as it stands now.
   * Permission `tasks.journal` (medium) and `tasks.read` (minimal). Since 1.0.
   */
  "tasks.listRecords": { args: TasksListRecordsArgs; value: ListOfTaskRecord };
  /**
   * Searches the tasks the plugin reads, open and done. It finds a task by what tasks.get tells of
   * it: its title, description, tags, steps and, where docs.read reaches it, its page. It never
   * says that something out of reach matched. Permission `tasks.read` (minimal). Part of it needs
   * `docs.read` (minimal) too. Since 1.0.
   */
  "tasks.search": { args: TasksSearchArgs; value: SomeOfTaskFound };
  /**
   * Says which rows a folder of Tisty's own shows in the sidebar. Tisty draws them. The words come
   * from the manifest: only the names of agents and skills are free. A row that names what the
   * plugin may not read, or what is not under the root, is left out without a word, and a document
   * of the folder that no row names goes at the end, so none is hidden. Tisty keeps the last tree
   * on this computer and shows it when it opens, until the plugin is turned off, removed or
   * updated. One plugin draws a folder at a time: Tisty's own first, and otherwise the first by its
   * id. Permission `ui.trees` (minimal). Part of it needs `ui.commands` (minimal) too. Since 1.0.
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
   * It does nothing out of a view in front. Permission `ui.views` (minimal). Since 1.0.
   */
  "ui.leave": { args: UiLeaveArgs; value: null };
  /**
   * Opens a task, a document, its earlier versions, a tag, a file, the plugin's own settings or the
   * page of its folder in Tisty. It answers the same whether or not there is such a thing, so a
   * plugin learns nothing it could not read. A file, the earlier versions of a document and the
   * plugin's own settings open only right after the person presses something in the page.
   * Permission `ui.open` (minimal). Since 1.0.
   */
  "ui.open": { args: UiOpenArgs; value: null };
  /**
   * Saves a file the plugin made where the person says, in Tisty's own dialog. Once for a click or
   * a key in the frame that asks, within a second. Tisty paints a png or a jpg from the SVG, at
   * twice its size where that fits and a jpg on white; an svg is saved without what it could run or
   * fetch. The plugin is never told where it was saved. Permission `ui.save` (medium). Since 1.0.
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
   * asks for something to open while the page is there. The page reads again what it shows.
   * Permission `ui.trees` (minimal). Since 1.0.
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
   * permissions.check at what it was told it lacked. No permission. Since 1.0.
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
}

/** How a plugin calls Tisty: what goes away in the next major version is marked, with what to use. */
export interface TistyCall {
  <M extends keyof TistyMethods>(
    method: M,
    args: TistyMethods[M]["args"],
  ): Promise<TistyMethods[M]["value"]>;
}
