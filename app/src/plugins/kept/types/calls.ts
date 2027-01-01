// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";
import type {
  Answered,
  CommandDone,
  Deleted,
  DocsAppendArgs,
  DocsGetArgs,
  DocsListEntriesArgs,
  DocsListFoldersArgs,
  DocsUnflagArgs,
  DocsUpdateArgs,
  LinksGetCardArgs,
  ListOfKey,
  ListOfTaskCard,
  SaidData,
  SomeOfTaskFound,
  Stored,
  TasksGetArgs,
  TasksListRecordsArgs,
  TaskWritten,
} from "tisty-api";
import type { Activities, ActivityGetArgs } from "./activity";
import type { CardCopyPathArgs, CardOpenMenuArgs } from "./card";
import type { ClockListArgs, ClockRangArgs, ClockSetArgs, ListOfClockAlarm } from "./clock";
import type { CommandRunArgs } from "./command";
import type { DeviceFindProgramsArgs, DeviceRecordArgs, ListOfDeviceProgram } from "./device";
import type {
  DocAgreed,
  DocDrawn,
  DocEntries,
  DocRead,
  DocsAddEntryArgs,
  DocsCreateArgs,
  DocsCreateFolderArgs,
  DocsDrawArgs,
  DocsListArgs,
  DocsListed,
  DocsMoveArgs,
  DocsMoveEntryArgs,
  DocsRemoveEntriesArgs,
  DocsSearchArgs,
  DocsSetFieldsArgs,
  DocsUpdateEntryArgs,
  DocWritten,
  EntryMoved,
  ListOfFolderCard,
  SomeOfDocFound,
} from "./docs";
import type {
  DraftCard,
  DraftsDropArgs,
  DraftsGetArgs,
  DraftsHoldArgs,
  DraftsSaveArgs,
  ListOfDraftCard,
} from "./drafts";
import type { EventsChangedArgs } from "./events";
import type {
  FileAdded,
  FileRead,
  FileSetAside,
  FilesAddArgs,
  FilesForgetAsideArgs,
  FilesListArgs,
  FilesListAsideArgs,
  FilesPutBackArgs,
  FilesReadArgs,
  FilesSetAsideArgs,
  ListOfAsideCard,
  ListOfFileCard,
} from "./files";
import type {
  Compared,
  HistoryCompareArgs,
  HistoryGetArgs,
  HistoryKeepArgs,
  HistoryListArgs,
  HistoryRestoreArgs,
  ListOfVersionCard,
  ThingRead,
} from "./history";
import type { LinkCard, LinksGetNetworkArgs, Network } from "./links";
import type { LiveChangedArgs, LiveDropArgs, LiveWatchArgs, Watching } from "./live";
import type {
  ListOfMirrorCard,
  MirrorDropArgs,
  MirrorListArgs,
  MirrorPauseArgs,
  MirrorRan,
  MirrorRunArgs,
  MirrorSetArgs,
  MirrorShapeArgs,
  MirrorsSet,
  Shaped,
} from "./mirror";
import type {
  Fetched,
  NetworkAskSiteArgs,
  NetworkFetchArgs,
  NetworkSignInArgs,
  SignedIn,
  SiteGiven,
} from "./network";
import type { Lacking, PermissionsAskArgs, PermissionsCheckArgs } from "./permissions";
import type {
  ListOfPlaceCard,
  PlacesAskArgs,
  PlacesChangedArgs,
  PlacesChosen,
  PlacesListArgs,
} from "./places";
import type {
  ListOfScriptCard,
  ProcessEnded,
  ProcessesDropArgs,
  ProcessesKeepArgs,
  ProcessesListArgs,
  ProcessesRunArgs,
  ScriptsKept,
} from "./processes";
import type {
  ListOfReviewCard,
  ReviewOpened,
  ReviewOutcome,
  ReviewsDropArgs,
  ReviewsListArgs,
  ReviewsOpenArgs,
  ReviewsOutcomeArgs,
  ReviewsProposeArgs,
} from "./reviews";
import type { Opened, Settled } from "./shared";
import type { SheetChangedArgs } from "./sheet";
import type {
  ListOfStoreCard,
  StoreDeleteArgs,
  StoreGetAllArgs,
  StoreGetArgs,
  StoreListArgs,
  StoreSetArgs,
} from "./store";
import type {
  ListOfTalkAgent,
  ListOfTalkCard,
  TalkOpened,
  TalkRead,
  TalksCheckArgs,
  TalksCloseArgs,
  TalksFillArgs,
  TalksGetArgs,
  TalksHandOffArgs,
  TalksListArgs,
  TalksOpenArgs,
  TalksSendArgs,
  TalksSetArgs,
  TalksStopArgs,
} from "./talks";
import type {
  ListOfTaskRecord,
  TaskRead,
  TasksCloseArgs,
  TasksCreateArgs,
  TasksListArgs,
  TasksSearchArgs,
  TasksUpdateArgs,
} from "./tasks";
import type { TextDrawn, TextsDrawArgs, TextsOpenLinkArgs } from "./texts";
import type { TreeShowArgs } from "./tree";
import type { UiOpenArgs, UiSaveArgs } from "./ui";
import type { ViewChangedArgs } from "./view";

/** Why a call was refused. None of them counts against the plugin. */
export type Refusal =
  /** The message is not JSON. Tisty lets the page go. */
  | "unreadable"
  /** The message is JSON, but no call: it has no method, or no id that serves. */
  | "malformed"
  /** Tisty has no such method, or this page may not call it. */
  | "unknown"
  /** The arguments are not what the method takes. */
  | "invalid"
  /** Tisty could not do it. */
  | "failed"
  /** A permission is missing, or a click of the person is: data.lacks tells which. */
  | "denied"
  /** Too many calls of the plugin are running, or it asks again too soon. */
  | "busy"
  /** The call took longer than its limit. */
  | "timeout"
  /**
   * The call was let go before its answer came: its page, its plugin or a permission it ran on is
   * gone.
   */
  | "stopped"
  /** The person turned assistants off in Settings, Agents, so no plugin writes tasks either. */
  | "agents-off"
  /** What the plugin may keep, or do in a day, is at its limit. */
  | "full"
  /** The person has not approved that file outside Tisty. */
  | "unapproved"
  /**
   * What it names is not there, or is out of the reach of the plugin, which Tisty never tells
   * apart.
   */
  | "missing"
  /** It is larger than Tisty takes, or the whole message is. */
  | "too-big"
  /** What it names is in reach and does not admit it: data.cause tells why. */
  | "unfit"
  /** It changed meanwhile, so nothing was written over it. */
  | "changed"
  /** It is locked, put away or closed. */
  | "locked"
  /** Another computer may hold something newer, or the text has not come down from it yet. */
  | "behind"
  /** The system does not let Tisty through. */
  | "barred"
  /** This system has no such thing. */
  | "absent"
  /** What it names is not running, and Tisty does not start it only to read it. */
  | "not-running"
  /**
   * The person turned off in Settings what this call needs. Only a call that names it among its own
   * refusals says it.
   */
  | "off"
  /** The person said no, so nothing was done. Do not ask again by yourself. */
  | "declined";

export interface RefusalData extends Before.RefusalData {
  readonly declined: SaidData;
  readonly off: SaidData;
}

export interface TistyMethods
  extends Omit<
    Before.TistyMethods,
    | "card.copyPath"
    | "card.openMenu"
    | "docs.addEntry"
    | "docs.append"
    | "docs.create"
    | "docs.draw"
    | "docs.get"
    | "docs.list"
    | "docs.listEntries"
    | "docs.listFolders"
    | "docs.moveEntry"
    | "docs.search"
    | "docs.unflag"
    | "docs.update"
    | "docs.updateEntry"
    | "links.getCard"
    | "links.getNetwork"
    | "network.fetch"
    | "permissions.ask"
    | "permissions.check"
    | "processes.run"
    | "store.delete"
    | "store.get"
    | "store.list"
    | "store.set"
    | "tasks.create"
    | "tasks.get"
    | "tasks.list"
    | "tasks.listRecords"
    | "tasks.search"
    | "tree.show"
    | "ui.open"
    | "ui.save"
  > {
  /**
   * Lists the documents the plugin reaches. Up to 500 at a time, oldest first, without their words.
   * A locked or archived one comes only with docs.locked. A folder that is not there, or out of its
   * reach, gives none. With every, only those that meet it, none when it names a folder or a
   * document out of reach, and apart names the ones nobody can tell yet. They come by age: to show
   * them as the sidebar does, take every page and sort by position. Permission `docs.read`
   * (minimal) or `docs.private` (risky). Part of it needs `docs.locked` (medium) too. Since 1.0.
   */
  "docs.list": { args: DocsListArgs; value: DocsListed };
  /**
   * Adds a text at the end of a document. Tisty keeps what it said before in its history, and tells
   * the person unless the entry is their own. In one an assistant obeys, only for a plugin that may
   * add in the folder of assistants itself, and the person reads it whole before it is written.
   * With no click or key of the person, a plugin with reviews.propose leaves it waiting for them,
   * and the answer names it in review; they read it as it would be when they open it. Permission
   * `docs.write` (medium) or `docs.add` (medium). Part of it needs `reviews.propose` (minimal) too.
   * Since 1.0.
   */
  "docs.append": { args: DocsAppendArgs; value: DocAgreed };
  /**
   * Creates a document in a folder the plugin reaches, or loose. Loose is only for a plugin that
   * reaches every document: one kept to a folder has to name it. Tisty tells the person. One whose
   * header has agent is for an assistant: only a plugin that may add in the folder of assistants
   * itself makes it, once the person read it whole and said yes. Left out, its folder is the one
   * its header asks for, and there on-{computer} stands for this computer. With no click or key of
   * the person, a plugin with reviews.propose leaves it waiting for them, and the answer names it
   * in review; they read it as it would be when they open it. Permission `docs.write` (medium) or
   * `docs.add` (medium). Part of it needs `reviews.propose` (minimal) too. Since 1.0.
   */
  "docs.create": { args: DocsCreateArgs; value: DocAgreed };
  /**
   * Tells what happened to some things: how often each changed, was read or run, and by whom. It
   * needs what reading each thing needs. Day by day, with no gaps. They are facts, and what Tisty
   * thinks of them comes apart in notes, score and parts. Runs and reads are kept for thirty days,
   * and only those of this computer. Nothing is told of the time the plugin could not have read a
   * thing, and what is not known is null, never zero. One that is not there, is out of reach or is
   * of a kind the plugin lacks the permission to read comes with a null activity. Any other refusal
   * is of the whole call, and so is lacking the permission for everything asked for. Permission
   * `activity.read` (medium). Part of it needs `docs.read` (minimal) and `docs.private` (risky) and
   * `tasks.read` (minimal) and `tasks.journal` (medium) and `history.read` (risky) and
   * `platform.wsl` (critical) too. Since 1.1.
   */
  "activity.get": { args: ActivityGetArgs; value: Activities };
  /**
   * Asks Tisty to wake the plugin at a time, once or again and again, or to stop. The person sees
   * it in Settings and may turn it off there: from then on it is declined, under that name. Only an
   * open page sets the first one, so a plugin whose page nothing else opens says awake in its
   * manifest. All the alarms of a plugin wake it a limited number of times a day, and what does not
   * fit comes once the next day. Permission `clock.own` (minimal). Since 1.1.
   */
  "clock.set": { args: ClockSetArgs; value: Opened };
  /**
   * Lists the alarms the plugin has set. Its own and no other's. One that has come and does not
   * repeat is not there, and one the person turned off is. Permission `clock.own` (minimal). Since
   * 1.1.
   */
  "clock.list": { args: ClockListArgs; value: ListOfClockAlarm };
  /**
   * Tells whether some programs are on this computer. Only those its permission names in the
   * manifest, which the person read before their yes. It never says where a program is, nor its
   * version, nor what else is installed, and nothing is run. Tisty looks where a terminal of the
   * person would, and in the usual folders of what installs programs. A folder that does not answer
   * within three seconds, as one of a network that is gone, is left out. Permission
   * `device.programs` (medium). Since 1.1.
   */
  "device.findPrograms": { args: DeviceFindProgramsArgs; value: ListOfDeviceProgram };
  /**
   * Records sound or takes a photo, and keeps it as a file inside Tisty. A window of Tisty records:
   * it says who asks, a sign is in sight while it goes on, and the person stops it when they want.
   * The plugin learns of the file only once the person accepts it, and closing the page that asked
   * ends it. Once the person accepts, the file stays in Tisty even if that page closes before the
   * answer comes. Nothing uses the file until the plugin puts it in a document or a task.
   * Permission `device.record` (risky). Since 1.1.
   */
  "device.record": { args: DeviceRecordArgs; value: Settled };
  /**
   * Holds what the person is writing, so nothing is lost before it is saved. For a document, an
   * entry, the block a window has open, or an entry that is not there yet. Tisty shares it among
   * windows: what two of them type is put together where it fits, and is two drafts where it does
   * not. Once the page closes it does what whenClosed says. Each place needs its own permission:
   * docs.write for a document or an entry, which the plugin has to read too, ui.blocks or
   * blocks.write for a block and docs.add for what is not there yet. Permission `docs.add` (medium)
   * or `docs.write` (medium) or `blocks.write` (medium) or `ui.blocks` (minimal). Since 1.1.
   */
  "drafts.hold": { args: DraftsHoldArgs; value: DraftCard };
  /**
   * Lists what the plugin holds and has not saved. The last one written goes last. What lost its
   * place comes too. Those of a place the plugin lacks the permission for do not. Permission
   * `docs.add` (medium) or `docs.write` (medium) or `blocks.write` (medium) or `ui.blocks`
   * (minimal). Since 1.1.
   */
  "drafts.get": { args: DraftsGetArgs; value: ListOfDraftCard };
  /**
   * Saves what is held. If somebody else wrote meanwhile, Tisty puts both together and changes no
   * byte nobody touched. When it cannot, or the draft is whole, it answers waiting and the draft
   * stays. An entry of a type no plugin rewrites whole goes in only when the person typed all that
   * is held. A block needs blocks.write: without it the draft stays. Permission `docs.add` (medium)
   * or `docs.write` (medium) or `blocks.write` (medium). Since 1.1.
   */
  "drafts.save": { args: DraftsSaveArgs; value: Settled };
  /**
   * Lets go of what is held, without saving it.  Permission `docs.add` (medium) or `docs.write`
   * (medium) or `blocks.write` (medium) or `ui.blocks` (minimal). Since 1.1.
   */
  "drafts.drop": { args: DraftsDropArgs; value: Settled };
  /**
   * Asks the person for files or a folder outside Tisty. Choosing is giving: there is no second
   * question, and the picker says what the plugin will do there. The plugin gets a name for each,
   * never where it is. Permission `files.pick` (medium) or `files.read` (risky) or `mirror.in`
   * (risky) or `mirror.out` (critical) or `mirror.obeyed` (critical) or `mirror.runnable`
   * (critical). Part of it needs `platform.wsl` (critical) too. Since 1.1.
   */
  "places.ask": { args: PlacesAskArgs; value: PlacesChosen };
  /**
   * Lists the places outside Tisty the person chose for the plugin. Each says how it stands on this
   * computer now: one whose folder is gone, or whose Linux distribution is not running, comes too.
   * No permission. Since 1.1.
   */
  "places.list": { args: PlacesListArgs; value: ListOfPlaceCard };
  /**
   * Lists the files of a place, a document, a task or a folder. Those of a place need files.read,
   * or files.pick when it is files chosen for once, and those kept inside Tisty need
   * files.attached. What a link leads out to, what keeps passwords or keys and what the system asks
   * the person about are left out. A page may come with fewer files, even none, and still have a
   * next. A file kept inside Tisty that is also used by something the person hid from plugins, a
   * locked document or a private one without its permission, is hidden with it. A file just put in
   * a document takes a few seconds to be told, and the call waits while Tisty has not yet looked at
   * what each document uses. Sizes, dates and types come in the person's language too. Permission
   * `files.pick` (medium) or `files.attached` (medium) or `files.read` (risky). Since 1.1.
   */
  "files.list": { args: FilesListArgs; value: ListOfFileCard };
  /**
   * Reads a file, in the form the plugin asks for. Tisty knows the formats, so the plugin does not.
   * A file of a place needs files.read, or files.pick when it is files chosen for once; one kept
   * inside Tisty needs files.attached for a preview and files.attached-content for the rest, and is
   * hidden with anything that uses it and the person hid from plugins. Passwords and keys come
   * covered, and veiled counts them. With secrets.pass the person is asked, however long they take,
   * whether they come covered, are left out or come as they are, and what they say holds for that
   * file while the page stays open and the file does not change, unless they choose to keep it for
   * longer: once they come as they are, veiled no longer counts them. It covers what it knows, and
   * a password made of common words may still show. The name of a file kept inside Tisty holds a
   * short print of all it says, so a very weak password that is the only thing covered could be
   * guessed from it. The print tells whether that file changed on this computer, and serves for
   * nothing else. Bytes that read as text come covered too, and a file that mixes two ways to write
   * letters is refused when one of them would uncover something. Permission `files.pick` (medium)
   * or `files.attached` (medium) or `files.read` (risky) or `files.attached-content` (risky). Part
   * of it needs `secrets.pass` (critical) too. Since 1.1.
   */
  "files.read": { args: FilesReadArgs; value: FileRead };
  /**
   * Keeps a file inside Tisty, and tells how to show it in a document. The person is told, with a
   * way to undo it while nothing uses it. It is in no document until something writes what cite
   * says. The same bytes the plugin brought before, or already sees, are not kept twice, and then
   * nobody is told. Permission `files.add` (medium). Part of it needs `files.pick` (medium) and
   * `files.read` (risky) too. Since 1.1.
   */
  "files.add": { args: FilesAddArgs; value: FileAdded };
  /**
   * Changes the fields and the tags of documents, and leaves their words alone. All of them, or
   * none. The person is told once, with a way to undo it. The fields that say what a document is,
   * such as kind, are not a plugin's to change, and tags have addTags and removeTags. Any change to
   * the header of a document written for an assistant, whom it is for among them, is shown to the
   * person first with every file it reaches, and only for a plugin let into the folder of
   * assistants itself: then nothing of the call is written before they say yes, and there is no
   * undo. With no click or key of the person, a plugin with reviews.propose leaves it waiting for
   * them, and the answer names it in review; they read it as it would be when they open it. A try
   * says nothing of a place that is already taken, only the call itself does. Permission
   * `docs.organize` (medium). Part of it needs `reviews.propose` (minimal) too. Since 1.1.
   */
  "docs.setFields": { args: DocsSetFieldsArgs; value: Settled };
  /**
   * Moves documents to a folder, changes their order or puts them away. All of them, or none. The
   * person is told once, with a way to undo it. Taking one out of the archive needs docs.locked
   * too: without it, it is out of the reach of the plugin. One an assistant obeys goes only for a
   * plugin let into the folder of assistants itself, and the person is shown first where it goes
   * and who reads it there: then nothing of the call is done before they say yes, and there is no
   * undo. With no click or key of the person, a plugin with reviews.propose leaves it waiting for
   * them, and the answer names it in review; they read it as it would be when they open it.
   * Permission `docs.organize` (medium). Part of it needs `docs.locked` (medium) and
   * `reviews.propose` (minimal) too. Since 1.1.
   */
  "docs.move": { args: DocsMoveArgs; value: Settled };
  /**
   * Makes a folder. The person is told, with a way to undo it. One with that name in the same place
   * is not made twice: it is told as made. Permission `docs.organize` (medium). Since 1.1.
   */
  "docs.createFolder": { args: DocsCreateFolderArgs; value: Settled };
  /**
   * Takes entries out of a document, one or several at once. All of them, or none. Tisty asks
   * nothing: it tells the person how many went and from which document, with a way to undo it that
   * puts each back in its place, beside whatever was written since. A whole entry goes with its
   * heading, and a day with the last of its pieces. No other byte of the document changes, but for
   * the blank lines they leave behind. In a type no plugin rewrites whole, only right after a click
   * or a key in the sheet of the plugin. docs.deleteEntry asks first. Permission `docs.write`
   * (medium). Since 1.1.
   */
  "docs.removeEntries": { args: DocsRemoveEntriesArgs; value: Settled };
  /**
   * Keeps a version of a document or of a file of a place. The person sees what is kept of a
   * document in Settings, and may delete it there. history.keep is enough. Of a document of a type
   * kept apart, docs.private for that type is asked for too. A plugin that may read neither the
   * document nor its history is not told which version it is nor whether it had another name, which
   * stays. Nor may it pass a version of a document to give it a name. With history.read too, it may
   * read the version it kept, which says what the item said then. That of a file of a place chosen
   * for good to read or to write stays on this computer, with those Tisty keeps each time it writes
   * over it: 20 of them, and 20 more with a name. A place only to bring from takes mirror.in, and a
   * mirror of the plugin that keeps the file now. For a file, history.keep is asked for with no
   * folder and when is only now: to keep one each time it changes, call this each time
   * places.changed tells of its folder, which takes files.hear and files.read. Permission
   * `history.keep` (minimal). Part of it needs `history.read` (risky) and `docs.private` (risky)
   * and `mirror.in` (risky) too. Since 1.1.
   */
  "history.keep": { args: HistoryKeepArgs; value: Settled };
  /**
   * Lists the versions there are of a document or of a file of a place, the latest first.
   * history.read is enough. Of a document of a type kept apart, docs.private for that type is asked
   * for too. Held to a folder, or beside a docs.read held to one, it reaches no further than that
   * folder. Of a file of a place chosen for good to read or to write, those Tisty kept each time it
   * wrote over it, which stay on this computer. A place only to bring from takes mirror.in, and a
   * mirror of the plugin that keeps the file now. None that came from a document whose history it
   * may not see. When the plugin does not read the file, none that came from a document that is
   * nowhere any more either, nor, held to a folder, from no document. Those left out are not told
   * of. Versions that read the same once their passwords and keys are covered are told as one. They
   * are given though the place does not open now; with none to give, it is refused by what keeps
   * the place from opening. Those of a file cannot be watched. Permission `history.read` (risky).
   * Part of it needs `docs.private` (risky) and `mirror.in` (risky) too. Since 1.1.
   */
  "history.list": { args: HistoryListArgs; value: ListOfVersionCard };
  /**
   * Reads what a document or a file of a place said in one of its versions. history.read is enough.
   * Of a document of a type kept apart, docs.private for that type is asked for too. A file of a
   * place only to bring from takes mirror.in, and a mirror of the plugin that keeps the file now. A
   * version that says what the document says now is missing for a plugin that may not read it,
   * unless it kept it. Passwords and keys come covered. Permission `history.read` (risky). Part of
   * it needs `docs.private` (risky) and `mirror.in` (risky) too. Since 1.1.
   */
  "history.get": { args: HistoryGetArgs; value: ThingRead };
  /**
   * Tells how two documents, files, versions or texts differ, line by line. Documents, files of a
   * place, versions of them, what is proposed or loose words, in any mix. A version needs what
   * history.get needs for it, and no more. What a document or a file says now needs what reading it
   * needs, and no history.read; something proposed, that the plugin proposed it itself or
   * reviews.read. All but loose words are compared with their passwords and keys covered, so a
   * password or key that changed is not told. No permission. Part of it needs `history.read`
   * (risky) and `docs.read` (minimal) and `docs.private` (risky) and `files.read` (risky) and
   * `mirror.in` (risky) and `reviews.propose` (minimal) and `reviews.read` (medium) too. Since 1.1.
   */
  "history.compare": { args: HistoryCompareArgs; value: Compared };
  /**
   * Proposes to go back to a version of a document or of a file of a place. For a document,
   * history.restore is enough. Of a document of a type kept apart, docs.private for that type is
   * asked for too. Tisty shows the person how they differ, and they decide. What it says now is
   * kept as one more version. The print of what it says after comes only to who may read it, and
   * going back to what it says already is missing for who may not, unless it kept that version and
   * has history.read. A file is written, so it has to be of a place chosen for good to write in it,
   * with mirror.out, or with mirror.obeyed or mirror.runnable when another program obeys it or runs
   * it. Permission `history.restore` (medium). Part of it needs `history.read` (risky) and
   * `docs.private` (risky) and `mirror.in` (risky) and `mirror.out` (critical) and `mirror.obeyed`
   * (critical) and `mirror.runnable` (critical) too. Since 1.1.
   */
  "history.restore": { args: HistoryRestoreArgs; value: Settled };
  /**
   * Asks for something Tisty holds, and hears of it each time it changes. Any call marked
   * x-tisty-watch: one that reads what Tisty already knows, with the permission of that call.
   * live.changed brings it the first time and on each change, every page in one, and says nothing
   * when it is as it was. Of what only grows, a change may bring only what is new or changed, as
   * kind more, for the page to join to what it has. docs.draw always draws what the document says
   * now, whatever the print. It ends when the page closes, and a page watches up to 16 things.
   * Neither the network nor a program can be watched. No permission. Since 1.1.
   */
  "live.watch": { args: LiveWatchArgs; value: Watching };
  /** Stops watching. One that is over already is no error. No permission. Since 1.1. */
  "live.drop": { args: LiveDropArgs; value: null };
  /**
   * Keeps things of Tisty and files outside it in step, in one way or both. Tisty watches both
   * sides, puts them together and asks the person only for what clashes. All the mirrors are kept,
   * or none, after one question that says both sides, the way and how many files. Outwards, only
   * what the person wrote goes by itself: the rest waits for their yes, unless they loosened it for
   * that mirror. Of a piece only its own words change: what was there and is not the mirror's is
   * never written over, and once the piece goes all the rest stays. A document left with no words
   * empties no file, and a file left with none empties no document. When a field or the title
   * changes, the document goes to its new file and the old one is taken away, with a copy kept.
   * Inwards it needs mirror.in, outwards mirror.out, mirror.obeyed too for texts another program
   * reads and obeys, and mirror.runnable for what it runs and its settings. Tisty tells those by
   * where each file ends up, every time it writes. It cannot know them all, so the question always
   * shows the files. Permission `mirror.in` (risky) or `mirror.out` (critical) or `mirror.obeyed`
   * (critical) or `mirror.runnable` (critical). Part of it needs `docs.read` (minimal) and
   * `files.read` (risky) too. Since 1.1.
   */
  "mirror.set": { args: MirrorSetArgs; value: MirrorsSet };
  /**
   * Lists what the plugin's mirrors keep in step, and how each thing stands. Each comes with the
   * worst of its files, why, and what can be done, in the person's language. How a file stands,
   * when it changed and what was left behind are told only where the plugin has mirror.in or
   * files.read. A mirror with nothing to keep is told too, on its own. One with no yes of the
   * person on this computer, as one set on another, names the places that wait for it, and
   * mirror.set asks for it again. When two documents go to one file, neither is written. Permission
   * `mirror.in` (risky) or `mirror.out` (critical) or `mirror.obeyed` (critical) or
   * `mirror.runnable` (critical). Part of it needs `docs.read` (minimal) and `files.read` (risky)
   * too. Since 1.1.
   */
  "mirror.list": { args: MirrorListArgs; value: ListOfMirrorCard };
  /**
   * Looks at the mirrors and brings them up to date now. Tisty already does it by itself soon after
   * something changes, and this does what it would do and nothing else: what is paused stays
   * paused, and what waits for the person goes on waiting and is told so. It is told of the
   * plugin's own mirrors, or of the one and the thing it names. One round at a time, and one every
   * two seconds. Permission `mirror.in` (risky) or `mirror.out` (critical) or `mirror.obeyed`
   * (critical) or `mirror.runnable` (critical). Part of it needs `docs.read` (minimal) too. Since
   * 1.1.
   */
  "mirror.run": { args: MirrorRunArgs; value: MirrorRan };
  /**
   * Pauses the plugin's mirrors on this computer, or goes on with them. A whole mirror, one thing
   * of it, one of its places, or that thing there. To go on takes back the pause of that very thing
   * and no other: one of a part of it stays. What the person paused only they let go on, and then
   * it answers waiting. The person sees it in Settings, and may do the same there. Permission
   * `mirror.in` (risky) or `mirror.out` (critical) or `mirror.obeyed` (critical) or
   * `mirror.runnable` (critical). Since 1.1.
   */
  "mirror.pause": { args: MirrorPauseArgs; value: Settled };
  /**
   * Undoes a mirror, takes some things out of it, or takes away the files of those or of one place,
   * only if the person agrees. What it kept in Tisty stays, and so does a file somebody changed
   * since Tisty wrote it. With of or place, the mirror goes on for all the rest. With remove,
   * mirror.pause brings back what was let go. Without it, only the person does, in Settings: until
   * then mirror.list shows it as paused by them, and a file that differs from its document by then
   * clashes and is not written over. Several things are one question and go all or none: one that
   * is missing, or that has a file that cannot go, refuses them all before the person is asked. A
   * plugin that may not read those files is not told so: the person sees it, and it answers
   * declined. Of anything else, the question says which files stay and why, and the answer does
   * not. Permission `mirror.in` (risky) or `mirror.out` (critical) or `mirror.obeyed` (critical) or
   * `mirror.runnable` (critical). Since 1.1.
   */
  "mirror.drop": { args: MirrorDropArgs; value: Settled };
  /**
   * Takes out of a file a line or an item of a list the person wrote, and keeps it to give it back.
   * The person is always asked first, over the exact change. Nothing else in the file changes, its
   * comments included. The piece is kept on this computer alone, where no plugin reads it, and the
   * person can give it back in Settings even without the plugin. It needs mirror.runnable for a
   * file another program runs and for its settings, or mirror.obeyed for a text it obeys. What a
   * mirror of Tisty put there is taken away with mirror.drop. Permission `mirror.obeyed` (critical)
   * or `mirror.runnable` (critical). Since 1.1.
   */
  "files.setAside": { args: FilesSetAsideArgs; value: FileSetAside };
  /**
   * Gives back to its file a piece that files.setAside took out. The person is always asked first,
   * over the exact change. When nothing else wrote in the file, it is left byte by byte as it was.
   * When its place changed, they see where the piece would go now. When the file says it again
   * already, nobody is asked, nothing is written, and it is set aside no more. It needs the
   * permission setting it aside needed. Permission `mirror.obeyed` (critical) or `mirror.runnable`
   * (critical). Since 1.1.
   */
  "files.putBack": { args: FilesPutBackArgs; value: Settled };
  /**
   * Stops keeping a piece that files.setAside took out, without giving it back to its file. The
   * person is always asked first, over the whole piece with its passwords and keys covered, because
   * after a yes Tisty cannot put it back. The file is neither read nor written, so it works when
   * the file or its place is gone. A piece its file says again needs no question: files.putBack
   * lets it go. It needs the permission setting it aside needed. Permission `mirror.obeyed`
   * (critical) or `mirror.runnable` (critical). Since 1.1.
   */
  "files.forgetAside": { args: FilesForgetAsideArgs; value: Settled };
  /**
   * Lists the pieces the plugin set aside on this computer that are not back yet. Only its own, the
   * oldest first, in pages. What each one says comes only with files.read and in a place the person
   * lets the plugin read. Permission `mirror.obeyed` (critical) or `mirror.runnable` (critical).
   * Part of it needs `files.read` (risky) too. Since 1.1.
   */
  "files.listAside": { args: FilesListAsideArgs; value: ListOfAsideCard };
  /**
   * Asks the person for an address the plugin may connect to. They write it, or take the one
   * proposed, and see it whole. Out on the internet it is https and needs network.site. This
   * computer or their own network needs network.local, and may be http. Where it leads is looked at
   * again each time something is sent. One already given is not asked again, unless the plugin has
   * talked with an agent. Tisty's own is never given. Permission `network.site` (risky) or
   * `network.local` (risky). Since 1.1.
   */
  "network.askSite": { args: NetworkAskSiteArgs; value: SiteGiven };
  /**
   * Lets the person sign in to an account of a service. Tisty opens their browser and keeps the
   * key. The plugin never sees it, nor the password: it names the account in network.fetch, which
   * needs no other permission for it. The key goes only to the hosts the manifest gives for that
   * account, and the person sees them all. When a new version adds one, they sign in again before
   * it goes there. Tisty renews the key while the service lets it. The plugin can do with the
   * account all that the service lets that key do. Permission `network.signIn` (risky). Since 1.1.
   */
  "network.signIn": { args: NetworkSignInArgs; value: SignedIn };
  /**
   * Proposes a change to a document, or a new one, without writing it. It waits until the person
   * takes it or leaves it, on the computer where it was proposed. It answers done, and nothing
   * waits, when the document says so already. Without docs.read it always answers waiting, so it
   * tells nothing of the document, and one that cannot be taken the person can only leave.
   * Permission `reviews.propose` (minimal). Part of it needs `docs.read` (minimal) too. Since 1.1.
   */
  "reviews.propose": { args: ReviewsProposeArgs; value: Settled };
  /**
   * Lists what waits for the person to decide. The newest first. With reviews.read, of all that the
   * plugin may read; with reviews.propose alone, only what it proposed itself. What is out of its
   * reach is neither told nor counted. The clashes in the plugin's own mirrors come too. Where it
   * lacks docs.read those of a document are not listed, nor is any where it lacks both mirror.in
   * and files.read for the file: mirror.list then says that how it stands is unknown, and what the
   * plugin lacks. Permission `reviews.propose` (minimal) or `reviews.read` (medium). Part of it
   * needs `docs.read` (minimal) and `history.read` (risky) and `mirror.in` (risky) and `mirror.out`
   * (critical) and `files.read` (risky) too. Since 1.1.
   */
  "reviews.list": { args: ReviewsListArgs; value: ListOfReviewCard };
  /**
   * Opens the window where the person decides. It may mark an answer to begin with, and the person
   * decides. With reviews.propose alone it opens only what the plugin proposed itself. It never
   * tells what they chose, but for a new document it may read: reviews.list no longer brings it
   * once they have, and reviews.outcome tells how one of its own ended. Permission
   * `reviews.propose` (minimal) or `reviews.read` (medium) or `mirror.in` (risky) or `mirror.out`
   * (critical). Part of it needs `docs.read` (minimal) too. Since 1.1.
   */
  "reviews.open": { args: ReviewsOpenArgs; value: ReviewOpened };
  /**
   * Tells how something the plugin itself proposed ended. It answers waiting until the person
   * decides, then done or declined, with the new document if they took one the plugin may read, and
   * nothing of what they saw or wrote. It answers only of what the plugin itself proposed. It can
   * be asked for 90 days after they decide. Permission `reviews.propose` (minimal). Since 1.1.
   */
  "reviews.outcome": { args: ReviewsOutcomeArgs; value: ReviewOutcome };
  /**
   * Takes back something the plugin itself proposed.  Permission `reviews.propose` (minimal). Since
   * 1.1.
   */
  "reviews.drop": { args: ReviewsDropArgs; value: Settled };
  /**
   * Asks the person to approve scripts once, so another program can run them from then on. They
   * read each one whole, with where it works and what it answers. If any of that changes they are
   * asked again, and the approved one goes on running meanwhile. What was approved already is not
   * asked again. Any program of the computer may use the lines it gives. They go on working while
   * the plugin is off, unless the person stops them too. Without the permission, or once the plugin
   * is removed, a line does nothing and ends well. Permission `processes.keep` (critical). Part of
   * it needs `platform.wsl` (critical) and `files.pick` (medium) and `files.read` (risky) too.
   * Since 1.1.
   */
  "processes.keep": { args: ProcessesKeepArgs; value: ScriptsKept };
  /**
   * Lists the scripts of the plugin the person approved, and whether each would run now. Nothing is
   * started to tell it. A script the person took back is not here any more. Permission
   * `processes.keep` (critical). Since 1.1.
   */
  "processes.list": { args: ProcessesListArgs; value: ListOfScriptCard };
  /**
   * Takes back the approval of a script of the plugin. From then on its lines do nothing and end
   * well, and one that is running is stopped. To use it again the person has to approve it again.
   * Permission `processes.keep` (critical). Since 1.1.
   */
  "processes.drop": { args: ProcessesDropArgs; value: Settled };
  /**
   * Reads what the plugin keeps, with what each hangs from. One name on every task it was kept for,
   * or all there is, in pages. What hangs from something the plugin may not read, or that is in the
   * trash, is left out as if it were not there. Permission `store.own` (minimal) or `store.synced`
   * (minimal). Since 1.1.
   */
  "store.getAll": { args: StoreGetAllArgs; value: ListOfStoreCard };
  /**
   * Tells the agents the person lets the plugin talk with, and what each one takes. The person adds
   * each one in Settings and says there which plugins may have it: a new plugin has none. No plugin
   * is told what runs. Tisty starts each one to know, so it needs a click. Only a plugin Tisty
   * reviewed has any of these calls: to any other they come off, unless the person turned them on
   * in Settings for one they are making. Permission `talks.open` (critical). Since 1.1.
   */
  "talks.check": { args: TalksCheckArgs; value: ListOfTalkAgent };
  /**
   * Opens a conversation with one of the person's agents, or goes on with one. Tisty says which
   * agent, where it may write, what is sent, whether it could tell that the agent asks first, and
   * that the plugin will see all the agent reads. What the agent asks, the person answers to Tisty
   * and never to the plugin. While it holds talks.open, a plugin sends something out only with
   * sends.confirmed, and the person allows each time. Permission `talks.open` (critical). Since
   * 1.1.
   */
  "talks.open": { args: TalksOpenArgs; value: TalkOpened };
  /**
   * Lists the conversations that are open, and those that can be gone on with. Only those the
   * plugin opened. Permission `talks.open` (critical). Since 1.1.
   */
  "talks.list": { args: TalksListArgs; value: ListOfTalkCard };
  /**
   * Puts words and things in the field where the person writes to the agent. Nothing is sent: the
   * person changes it, sends it or deletes it. Permission `talks.open` (critical). Since 1.1.
   */
  "talks.fill": { args: TalksFillArgs; value: Opened };
  /**
   * Sends a message to the agent, without the field. The person sees the message, who sends it and
   * a way to stop it. Permission `talks.send` (critical). Since 1.1.
   */
  "talks.send": { args: TalksSendArgs; value: Opened };
  /**
   * Reads what was said in a conversation, in pieces that do not depend on the agent. With
   * live.watch it comes as the agent answers. Passwords and keys come covered, and veiled counts
   * them. With secrets.pass the person is asked, however long they take, about the pieces that are
   * over: those they leave out come as ••••••••. Watched, nobody is asked and what the person let
   * through by itself is covered. Permission `talks.open` (critical). Part of it needs
   * `secrets.pass` (critical) too. Since 1.1.
   */
  "talks.get": { args: TalksGetArgs; value: TalkRead };
  /**
   * Proposes to change something the agent lets choose, as its model. The person confirms it.
   * Whether the agent asks before it does something is theirs alone. Permission `talks.open`
   * (critical). Since 1.1.
   */
  "talks.set": { args: TalksSetArgs; value: Opened };
  /**
   * Cuts what the agent is answering. The conversation stays open.  Permission `talks.open`
   * (critical). Since 1.1.
   */
  "talks.stop": { args: TalksStopArgs; value: Opened };
  /**
   * Closes a conversation, and the agent with all it opened. One closed already is no error.
   * Permission `talks.open` (critical). Since 1.1.
   */
  "talks.close": { args: TalksCloseArgs; value: Opened };
  /**
   * Goes on with a conversation in the terminal. Only of the agents Tisty knows how to go on with
   * there. Tisty opens it, or shows the line to paste. Permission `talks.open` (critical). Since
   * 1.1.
   */
  "talks.handOff": { args: TalksHandOffArgs; value: Opened };
  /**
   * Changes a task: its title, list, days, priority, reminders, tags and steps. What is left out
   * stays. The person is told, with a way to undo it, unless they did it with a click right before.
   * Permission `tasks.change` (medium). Part of it needs `notices.show` (medium) too. Since 1.1.
   */
  "tasks.update": { args: TasksUpdateArgs; value: Settled };
  /**
   * Closes a task as done, or opens it again. One that repeats goes on to its next day, and that
   * one comes back too. The person is told, with a way to undo it, unless they did it with a click
   * right before. Permission `tasks.close` (medium). Since 1.1.
   */
  "tasks.close": { args: TasksCloseArgs; value: Settled };
  /**
   * Draws a Markdown text the plugin already has, with no document behind it. The same HTML
   * docs.draw gives, to be seen with words.css of the sdk: its formulas as MathML, its code in
   * color and its diagrams drawn, in the light or dark Tisty wears now. What the text names is
   * never opened, whether it is there or not: a document, a task, a file, a picture or a sound is a
   * link with the words written in the text, a widget is its code, and nothing is asked of the
   * internet. Put it on the page as it comes. A text said little by little is drawn whole again
   * each time. htmlCharacters counts the characters of the HTML before its diagrams are drawn, so
   * what arrives may be longer. No permission. Since 1.1.
   */
  "texts.draw": { args: TextsDrawArgs; value: TextDrawn };
  /**
   * Opens one link of a text texts.draw drew, by its number. Once for a click or a key in the frame
   * that asks, within a second. An address of the internet or of mail is shown whole to the person
   * first, each time, and they say whether it opens. A document, a task or a file opens only when
   * the plugin already reaches it, and the answer is the same when it does not. Permission
   * `ui.open` (minimal). Since 1.1.
   */
  "texts.openLink": { args: TextsOpenLinkArgs; value: Opened };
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
   * with docs.locked. To a plugin made for 1.1 each entry and each piece comes with an id that
   * lasts and a print of its own, and the title of a note comes apart from its words. Permission
   * `docs.read` (minimal) or `docs.private` (risky). Part of it needs `docs.locked` (medium) too.
   * Since 1.0.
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
   * entries. Entries go by the ids docs.listEntries gives, and with no print they are drawn as they
   * are now. htmlCharacters counts the characters of the HTML before its diagrams are drawn, so
   * what arrives may be longer, and the first item comes whole even when it alone passes it.
   * Permission `docs.read` (minimal) or `docs.private` (risky). Part of it needs `docs.locked`
   * (medium) too. Since 1.0.
   */
  "docs.draw": { args: DocsDrawArgs; value: DocDrawn };
  /**
   * Lists the folders the plugin reaches. In the person's order. With docs.private alone, the ones
   * that hold a document of its type. Permission `docs.read` (minimal) or `docs.private` (risky).
   * Since 1.0.
   */
  "docs.listFolders": { args: DocsListFoldersArgs; value: ListOfFolderCard };
  /**
   * Puts a text in place of all a document says. Only while print names what it says now. Tisty
   * keeps what it said before in its history, and tells the person unless the entry is their own.
   * Permission `docs.write` (medium). Since 1.0.
   */
  "docs.update": { args: DocsUpdateArgs; value: DocWritten };
  /**
   * Adds an entry to a type, the way that type is written. Under today for a type written by days,
   * or one more for a type written by entries. It is the person's own word when they pressed or
   * typed in the sheet of the plugin they chose for that type right before, once for each write, or
   * when its words are the ones they wrote in the quick capture. In a document that is there
   * already, it is only while that sheet shows that very document. Otherwise it is the plugin's,
   * and in a type written by days its words go under the minute and the plugin's name. A note under
   * a day holds up to 140 characters, and an entry as many as its type takes. With doc in place of
   * kind, it goes in any document docs.listEntries reads: a note where the document is seen as
   * notes, and a section anywhere else. A document written by days takes its entries by kind. No
   * byte of the others changes, and the answer names the new one by an id that lasts. Permission
   * `docs.write` (medium) or `docs.add` (medium). Since 1.0.
   */
  "docs.addEntry": { args: DocsAddEntryArgs; value: DocWritten };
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
   * is becomes the task's. With no kind it stays in its document and goes before another, and no
   * byte of the others changes: a section goes with the ones under it, a note goes among the notes
   * or between the entries it can be in, and a day stays by its date. Permission `docs.write`
   * (medium). Part of it needs `tasks.write` (medium) too. Since 1.0.
   */
  "docs.moveEntry": { args: DocsMoveEntryArgs; value: EntryMoved };
  /**
   * Puts other words in one entry of a document, or in one piece of it. In any document
   * docs.listEntries reads, the diary too. A whole entry keeps its heading and its notes, which go
   * after the words; the words of others in it go with the ones it had. A note keeps its day, its
   * colour and its side. Once for each click or key in the sheet of the plugin, within a second.
   * Tisty keeps what the document said before in its history. It is the person's own word on the
   * terms docs.addEntry says. Its words, its colour and its mark change apart: what is left out
   * stays, and no other byte of the document changes. In a plugin made for 1.1 a note keeps its
   * title too, and only a type no plugin rewrites whole asks for the click or the key. Permission
   * `docs.write` (medium). Since 1.0.
   */
  "docs.updateEntry": { args: DocsUpdateEntryArgs; value: DocWritten };
  /**
   * Searches the documents the plugin reads, best match first. It looks in titles and words with
   * Tisty's own search, and never says that something out of reach matched. A locked or archived
   * document is found only with docs.locked. In titles alone it counts for no limit, and a blank
   * query gives what was changed last. Permission `docs.read` (minimal) or `docs.private` (risky).
   * Part of it needs `docs.locked` (medium) too. Since 1.0.
   */
  "docs.search": { args: DocsSearchArgs; value: SomeOfDocFound };
  /**
   * Reads the links between the tasks and the documents the plugin reaches. With the tags and the
   * files beside them. It is null while Tisty has not read the links yet. Permission `links.read`
   * (minimal). Since 1.0.
   */
  "links.getNetwork": { args: LinksGetNetworkArgs; value: Network | null };
  /**
   * Reads what is beside one task or document. It names only what the plugin reaches. It is null
   * for a tag or a file, and while Tisty has not read the links yet. relations says in one list
   * what partOf, parts, origin, born, ideasFrom, ideas, pageOf, pages, languages, tags, files,
   * cites, mentions, citedBy and mentionedBy say apart. Permission `links.read` (minimal). Since
   * 1.0.
   */
  "links.getCard": { args: LinksGetCardArgs; value: LinkCard | null };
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
   * Sends a request to a host the person approved. Tisty sends it, since a frame reaches nothing by
   * itself. A redirect is followed only to another approved host, and with a secret only to its
   * own: to any other, the answer is the redirect itself, with its location. A GET or a HEAD that
   * gets no whole answer goes again by itself, twice at most and within the same time. Anything
   * else goes once, and may have reached the host though it fails, so think before sending it
   * again. A file goes as files.read would give its bytes, with passwords and keys always covered,
   * even those the person let the plugin read as they are. One they said to leave out is refused.
   * Once a plugin has talked with an agent, the person sees each request whole and lets it out, and
   * so with each place it is sent on to, however long they take, and none goes again by itself. A
   * no to one of those leaves the redirect as the answer, since the request before it did go.
   * Permission `network.fetch` (risky) or `network.site` (risky) or `network.local` (risky) or
   * `network.signIn` (risky). Since 1.0.
   */
  "network.fetch": { args: NetworkFetchArgs; value: Fetched };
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
   * Asks the person to run a script once on this computer. They read it whole every time, with what
   * it is sent, its variables and the folder it works in, and a yes is never remembered. When it
   * ends, or the plugin or Tisty does, Tisty ends what it started too, but for what steps out on
   * purpose. A password or a key in what it is sent is told to the person, who decides, and never
   * to the plugin. Permission `processes.run` (critical). Part of it needs `platform.wsl`
   * (critical) too. Since 1.0.
   */
  "processes.run": { args: ProcessesRunArgs; value: ProcessEnded };
  /**
   * Reads what the plugin kept under a name. What a plugin keeps is its own and stays on this
   * computer, or goes to the person's others when it was kept with sync. A name is one for each
   * thing it hangs from. Permission `store.own` (minimal) or `store.synced` (minimal). Since 1.0.
   */
  "store.get": { args: StoreGetArgs; value: Stored };
  /**
   * Keeps something under a name, in place of what was there. With sync it goes to the person's
   * other computers: of two that keep the same name, the last one stands, and two that keep
   * different names never step on each other. Tisty holds each version of it for good, so keep what
   * is settled, not each step on the way. Kept again with sync as false, it stays here and leaves
   * the others. What hangs from a task that repeats goes on with its next turn, when it is synced.
   * Permission `store.own` (minimal) or `store.synced` (minimal). Since 1.0.
   */
  "store.set": { args: StoreSetArgs; value: null };
  /**
   * Lets go of what the plugin kept under a name. Every other name stays as it is. Permission
   * `store.own` (minimal) or `store.synced` (minimal). Since 1.0.
   */
  "store.delete": { args: StoreDeleteArgs; value: Deleted };
  /**
   * Lists the names the plugin kept something under. In alphabetical order. Permission `store.own`
   * (minimal) or `store.synced` (minimal). Since 1.0.
   */
  "store.list": { args: StoreListArgs; value: ListOfKey };
  /**
   * Lists the tasks the plugin reaches. Up to 500 at a time, oldest first. One that was dropped, or
   * put out of sight, is never told. A list that is not there, or out of its reach, gives none. So
   * does a filter that names a task out of its reach. Permission `tasks.read` (minimal). Since 1.0.
   */
  "tasks.list": { args: TasksListArgs; value: ListOfTaskCard };
  /**
   * Reads one task whole: its description, its steps and its page. An open one or a done one.
   * Permission `tasks.read` (minimal). Part of it needs `docs.read` (minimal) too. Since 1.0.
   */
  "tasks.get": { args: TasksGetArgs; value: TaskRead };
  /**
   * Creates a task of the person's in a list the plugin reaches. From then on the plugin only
   * leaves notes on it, as on any other of theirs. A plugin kept to one list has to name it. Tisty
   * writes it as this computer's agent, signed by the plugin, and tells the person. With a source
   * that has a task already, open or done, it writes nothing and gives that one back; one the
   * person deleted or dropped is not made again. Where two computers make it before either syncs,
   * Tisty may keep only one, or leave both: called again with the same source, it gives back one
   * that stands. Permission `tasks.write` (medium). Part of it needs `notices.show` (medium) too.
   * Since 1.0.
   */
  "tasks.create": { args: TasksCreateArgs; value: TaskWritten };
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
}

export interface PluginMethods
  extends Omit<Before.PluginMethods, "command.run" | "events.changed" | "sheet.changed"> {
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
   * Runs one of the plugin's commands, which the person chose. Answer when it is done, with null
   * unless it opened a menu. If it fails, Tisty tells the person that the plugin did not do it.
   * When it failed because Tisty refused one of its calls meanwhile, answer with the code and the
   * message of that refusal, and Tisty tells them why in its own words; it shows no words of the
   * plugin. Until then the plugin may open and ask what a click of the person lets it. Permission
   * `ui.commands` (minimal). Since 1.0.
   */
  "command.run": { args: CommandRunArgs; value: CommandDone | null };
  /**
   * Tells a sheet to look at its document again. It comes when any of these changes, and with the
   * same ones when the document says something else: read it then with docs.get. The first ones
   * come in the hello of the page, as sheet. Permission `ui.sheets` (medium) or `ui.sheets-others`
   * (risky). Since 1.0.
   */
  "sheet.changed": { args: SheetChangedArgs; value: null };
}
