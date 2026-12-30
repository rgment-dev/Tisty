// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";
import type { Deleted, ListOfKey, SaidData, Stored } from "tisty-api";
import type { Activity, ActivityGetArgs } from "./activity";
import type { ClockRangArgs, ClockSetArgs } from "./clock";
import type { DeviceRecordArgs } from "./device";
import type { DocsCreateFolderArgs, DocsMoveArgs, DocsSetFieldsArgs } from "./docs";
import type {
  DraftCard,
  DraftsDropArgs,
  DraftsGetArgs,
  DraftsHoldArgs,
  DraftsSaveArgs,
  ListOfDraftCard,
} from "./drafts";
import type {
  FileAdded,
  FileRead,
  FilesAddArgs,
  FilesListArgs,
  FilesReadArgs,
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
import type { NetworkAskSiteArgs, NetworkSignInArgs, SignedIn, SiteGiven } from "./network";
import type { ListOfPlaceCard, PlacesAskArgs, PlacesChosen, PlacesListArgs } from "./places";
import type {
  EarlierDropped,
  ListOfEarlierScript,
  ListOfScriptCard,
  ProcessesDropArgs,
  ProcessesDropEarlierArgs,
  ProcessesKeepArgs,
  ProcessesListArgs,
  ProcessesListEarlierArgs,
  ScriptsKept,
} from "./processes";
import type {
  ListOfReviewCard,
  ReviewsDropArgs,
  ReviewsListArgs,
  ReviewsOpenArgs,
  ReviewsProposeArgs,
} from "./reviews";
import type { Opened, Settled } from "./shared";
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
import type { TasksCloseArgs, TasksUpdateArgs } from "./tasks";
import type { TreeShowArgs } from "./tree";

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
  /** The person turned off in Settings what this call needs. */
  | "off";

export interface RefusalData extends Before.RefusalData {
  readonly off: SaidData;
}

export interface TistyMethods
  extends Omit<
    Before.TistyMethods,
    "store.delete" | "store.get" | "store.list" | "store.set" | "tree.show"
  > {
  /**
   * Tells what happened to something: how often it changed, was read or run, and by whom. It needs
   * what reading the thing needs. Day by day, with no gaps. They are facts, and what Tisty thinks
   * of them comes apart in notes. Permission `activity.read` (medium). Since 1.1.
   */
  "activity.get": { args: ActivityGetArgs; value: Activity };
  /**
   * Asks Tisty to wake the plugin at a time, once or again and again, or to stop. The person sees
   * it in Settings. Permission `clock.own` (minimal). Since 1.1.
   */
  "clock.set": { args: ClockSetArgs; value: Opened };
  /**
   * Records sound or takes a photo, and keeps it as a file inside Tisty. A sign is in sight while
   * it records, and the person stops it when they want. Permission `device.record` (risky). Since
   * 1.1.
   */
  "device.record": { args: DeviceRecordArgs; value: Settled };
  /**
   * Holds what the person is writing, so nothing is lost before it is saved. For a document, an
   * entry, or an entry that is not there yet. Tisty shares it among windows and, if the page
   * closes, saves it when it goes in cleanly and keeps it when it does not. It needs what writing
   * there needs. Permission `docs.add` (medium) or `docs.write` (medium). Since 1.1.
   */
  "drafts.hold": { args: DraftsHoldArgs; value: DraftCard };
  /**
   * Lists what the plugin holds and has not saved. What lost its place comes too. Permission
   * `docs.add` (medium) or `docs.write` (medium). Since 1.1.
   */
  "drafts.get": { args: DraftsGetArgs; value: ListOfDraftCard };
  /**
   * Saves what is held. If somebody else wrote meanwhile, Tisty puts both together. When it cannot,
   * it answers waiting and the person decides. Permission `docs.add` (medium) or `docs.write`
   * (medium). Since 1.1.
   */
  "drafts.save": { args: DraftsSaveArgs; value: Settled };
  /**
   * Lets go of what is held, without saving it.  Permission `docs.add` (medium) or `docs.write`
   * (medium). Since 1.1.
   */
  "drafts.drop": { args: DraftsDropArgs; value: Settled };
  /**
   * Asks the person for files or a folder outside Tisty. Choosing is giving: there is no second
   * question, and the picker says what the plugin will do there. The plugin gets a name for each,
   * never where it is. Permission `files.pick` (medium) or `files.read` (risky) or `mirror.in`
   * (risky) or `mirror.out` (critical) or `mirror.obeyed` (critical) or `mirror.runnable`
   * (critical). Since 1.1.
   */
  "places.ask": { args: PlacesAskArgs; value: PlacesChosen };
  /**
   * Lists the places outside Tisty the person chose for the plugin. One chosen on another computer
   * comes too, and says that nobody told where it goes on this one. No permission. Since 1.1.
   */
  "places.list": { args: PlacesListArgs; value: ListOfPlaceCard };
  /**
   * Lists the files of a place, a document, a task or a folder. Those of a place need files.read,
   * and those kept inside Tisty need files.attached. Sizes, dates and types come in the person's
   * language too. Permission `files.attached` (medium) or `files.read` (risky). Since 1.1.
   */
  "files.list": { args: FilesListArgs; value: ListOfFileCard };
  /**
   * Reads a file, in the form the plugin asks for. Tisty knows the formats, so the plugin does not.
   * A file of a place needs files.read, or files.pick when it was chosen for once; one kept inside
   * Tisty needs files.attached for a preview and files.attached-content for the rest. Passwords and
   * keys come covered, and veiled counts them: with secrets.pass, the person is asked what to do
   * with them. Permission `files.pick` (medium) or `files.attached` (medium) or `files.read`
   * (risky) or `files.attached-content` (risky). Part of it needs `secrets.pass` (critical) too.
   * Since 1.1.
   */
  "files.read": { args: FilesReadArgs; value: FileRead };
  /**
   * Keeps a file inside Tisty, and tells how to show it in a document. The person is told, with a
   * way to undo it. It is in no document until something writes what cite says. Permission
   * `files.add` (medium). Since 1.1.
   */
  "files.add": { args: FilesAddArgs; value: FileAdded };
  /**
   * Changes the fields and the tags of a document, and leaves its words alone. The person is told,
   * with a way to undo it. Permission `docs.organize` (medium). Since 1.1.
   */
  "docs.setFields": { args: DocsSetFieldsArgs; value: Settled };
  /**
   * Moves documents to a folder, changes their order or puts them away. All of them, or none. The
   * person is told once, with a way to undo it. Permission `docs.organize` (medium). Since 1.1.
   */
  "docs.move": { args: DocsMoveArgs; value: Settled };
  /**
   * Makes a folder. The person is told, with a way to undo it. One with that name in the same place
   * is not made twice: it is told as made. Permission `docs.organize` (medium). Since 1.1.
   */
  "docs.createFolder": { args: DocsCreateFolderArgs; value: Settled };
  /**
   * Keeps a version of a document, a file or own data. The person sees what is kept in Settings,
   * and may delete it there. That of a file stays on this computer. Permission `history.keep`
   * (minimal). Since 1.1.
   */
  "history.keep": { args: HistoryKeepArgs; value: Settled };
  /**
   * Lists the versions there are of something, the latest first. It needs what reading the thing
   * needs. Of a document of a type kept apart, as the diary, only with docs.private for it.
   * Permission `history.read` (risky). Since 1.1.
   */
  "history.list": { args: HistoryListArgs; value: ListOfVersionCard };
  /**
   * Reads what something said in one of its versions. It needs what reading the thing needs.
   * Passwords and keys come covered when it was a file outside Tisty. Permission `history.read`
   * (risky). Part of it needs `secrets.pass` (critical) too. Since 1.1.
   */
  "history.get": { args: HistoryGetArgs; value: ThingRead };
  /**
   * Tells how two things differ, line by line. Versions, documents, files, own data or loose words,
   * in any mix. It needs what reading each of them needs. No permission. Part of it needs
   * `history.read` (risky) and `docs.read` (minimal) and `files.read` (risky) and
   * `files.attached-content` (risky) and `store.own` (minimal) and `secrets.pass` (critical) too.
   * Since 1.1.
   */
  "history.compare": { args: HistoryCompareArgs; value: Compared };
  /**
   * Proposes to go back to a version. It needs what reading the thing needs. Tisty shows the person
   * how they differ, and they decide. What it says now is kept as one more version. Permission
   * `history.restore` (medium). Since 1.1.
   */
  "history.restore": { args: HistoryRestoreArgs; value: Settled };
  /**
   * Asks for something Tisty holds, and hears of it each time it changes. Any call that reads what
   * Tisty already knows, with the permission of that call. live.changed brings it whole the first
   * time, and again on each change: with no pages, nothing twice and nothing old. It ends when the
   * page closes. Neither the network nor a program can be watched. No permission. Since 1.1.
   */
  "live.watch": { args: LiveWatchArgs; value: Watching };
  /** Stops watching. One that is over already is no error. No permission. Since 1.1. */
  "live.drop": { args: LiveDropArgs; value: null };
  /**
   * Keeps things of Tisty and files outside it in step, in one way or both. Tisty watches both
   * sides, puts them together and asks the person only for what clashes. All the mirrors are kept,
   * or none, after one question that says both sides, the way and how many files. Outwards, only
   * what the person wrote goes by itself: the rest waits for their yes, unless they loosened it for
   * that mirror. A document left with no words empties no file, and a file left with none empties
   * no document. When a field or the title changes, the document goes to its new file and the old
   * one is taken away, with a copy kept. Inwards it needs mirror.in, outwards mirror.out,
   * mirror.obeyed too for texts another program reads and obeys, and mirror.runnable for what it
   * runs and its settings. Permission `mirror.in` (risky) or `mirror.out` (critical) or
   * `mirror.obeyed` (critical) or `mirror.runnable` (critical). Part of it needs `secrets.pass`
   * (critical) too. Since 1.1.
   */
  "mirror.set": { args: MirrorSetArgs; value: MirrorsSet };
  /**
   * Lists what the plugin's mirrors keep in step, and how each thing stands. Each comes with the
   * worst of its files, why, and what can be done, in the person's language. A mirror with nothing
   * to keep is told too, on its own. When two documents go to one file, neither is written until
   * the person chooses, with reviews.open, and their choice is kept on that computer. Permission
   * `mirror.in` (risky) or `mirror.out` (critical) or `mirror.obeyed` (critical) or
   * `mirror.runnable` (critical). Since 1.1.
   */
  "mirror.list": { args: MirrorListArgs; value: ListOfMirrorCard };
  /**
   * Looks at the mirrors and brings them up to date now. Tisty already does it by itself soon after
   * something changes. Permission `mirror.in` (risky) or `mirror.out` (critical) or `mirror.obeyed`
   * (critical) or `mirror.runnable` (critical). Since 1.1.
   */
  "mirror.run": { args: MirrorRunArgs; value: MirrorRan };
  /**
   * Pauses the plugin's mirrors on this computer, or goes on with them. A whole mirror, one thing
   * of it, one of its places, or that thing there. The person sees it in Settings, and may do the
   * same there. Permission `mirror.in` (risky) or `mirror.out` (critical) or `mirror.obeyed`
   * (critical) or `mirror.runnable` (critical). Since 1.1.
   */
  "mirror.pause": { args: MirrorPauseArgs; value: Settled };
  /**
   * Undoes a mirror. Its files stay, or go if the person agrees. What it kept in Tisty stays.
   * Permission `mirror.in` (risky) or `mirror.out` (critical) or `mirror.obeyed` (critical) or
   * `mirror.runnable` (critical). Since 1.1.
   */
  "mirror.drop": { args: MirrorDropArgs; value: Settled };
  /**
   * Asks the person for an address the plugin may connect to. They write it, or take the one
   * proposed, and see it whole. This computer or their own network needs network.local. Permission
   * `network.site` (risky) or `network.local` (risky). Since 1.1.
   */
  "network.askSite": { args: NetworkAskSiteArgs; value: SiteGiven };
  /**
   * Lets the person sign in to an account of a service. Tisty opens their browser and keeps the
   * key. The plugin never sees it, nor the password: it names the account in network.fetch.
   * Permission `network.signIn` (risky). Since 1.1.
   */
  "network.signIn": { args: NetworkSignInArgs; value: SignedIn };
  /**
   * Proposes a change to a document, or a new one, without writing it. It waits until the person
   * takes it or leaves it, so it always answers waiting. Permission `reviews.propose` (minimal).
   * Since 1.1.
   */
  "reviews.propose": { args: ReviewsProposeArgs; value: Settled };
  /**
   * Lists what waits for the person to decide. Only of what the plugin may read. Permission
   * `reviews.read` (medium). Since 1.1.
   */
  "reviews.list": { args: ReviewsListArgs; value: ListOfReviewCard };
  /**
   * Opens the window where the person decides. It may mark an answer to begin with, and the person
   * decides. It never tells what they chose: reviews.list no longer brings it once they have.
   * Permission `reviews.read` (medium). Since 1.1.
   */
  "reviews.open": { args: ReviewsOpenArgs; value: Opened };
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
   * it needs `platform.wsl` (critical) too. Since 1.1.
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
   * Lists the scripts the person approved before 1.1, which other programs still run. They are of
   * no plugin, so any that holds the permission sees them. Without platform.wsl, those inside a
   * Linux distribution are left out. Nothing is started to tell it. Permission `processes.keep`
   * (critical). Part of it needs `platform.wsl` (critical) too. Since 1.1.
   */
  "processes.listEarlier": { args: ProcessesListEarlierArgs; value: ListOfEarlierScript };
  /**
   * Asks the person to take back scripts they approved before 1.1. It always asks, since nobody
   * kept which plugin they were approved for. The question tells each one, the programs it runs in
   * and the files that change. If one of them changed between the question and the yes, nothing is
   * done and the call is refused as changed. Permission `processes.keep` (critical). Part of it
   * needs `platform.wsl` (critical) too. Since 1.1.
   */
  "processes.dropEarlier": { args: ProcessesDropEarlierArgs; value: EarlierDropped };
  /**
   * Reads what the plugin keeps, with what each hangs from. One name on every task it was kept for,
   * or all there is, in pages. What hangs from something the plugin may not read, or that is in the
   * trash, is left out as if it were not there. Permission `store.own` (minimal) or `store.synced`
   * (minimal). Since 1.1.
   */
  "store.getAll": { args: StoreGetAllArgs; value: ListOfStoreCard };
  /**
   * Tells the agents the person connected, and what each one takes. Tisty starts each one to know,
   * so it needs a click. Permission `talks.open` (critical). Since 1.1.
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
   * live.watch it comes as the agent answers. Passwords and keys come covered without secrets.pass.
   * Permission `talks.open` (critical). Part of it needs `secrets.pass` (critical) too. Since 1.1.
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
   * Permission `tasks.change` (medium). Since 1.1.
   */
  "tasks.update": { args: TasksUpdateArgs; value: Settled };
  /**
   * Closes a task as done, or opens it again. One that repeats goes on to its next day. The person
   * is told, with a way to undo it, unless they did it with a click right before. Permission
   * `tasks.close` (medium). Since 1.1.
   */
  "tasks.close": { args: TasksCloseArgs; value: Settled };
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
   * Says which rows a folder of Tisty's own shows in the sidebar. Tisty draws them. The words come
   * from the manifest: only the names of agents and skills are free. A row that names what the
   * plugin may not read, or what is not under the root, is left out without a word, and a document
   * of the folder that no row names goes at the end, so none is hidden. Tisty keeps the last tree
   * on this computer and shows it when it opens, until the plugin is turned off, removed or
   * updated. One plugin draws a folder at a time: Tisty's own first, and otherwise the first by its
   * id. Permission `ui.trees` (minimal). Part of it needs `ui.commands` (minimal) too. Since 1.0.
   */
  "tree.show": { args: TreeShowArgs; value: null };
}

export interface PluginMethods extends Before.PluginMethods {
  /**
   * Tells the plugin that a time it asked for has come. With no page open, Tisty opens the one out
   * of sight. What passed while Tisty was closed comes when it opens. Permission `clock.own`
   * (minimal). Since 1.1.
   */
  "clock.rang": { args: ClockRangArgs; value: null };
  /**
   * Brings what the plugin watches, the first time and each time it changes. While the page has not
   * answered one, the next ones are told together, and none is lost. No permission. Since 1.1.
   */
  "live.changed": { args: LiveChangedArgs; value: null };
  /**
   * Turns a piece of a file into Markdown, or back. Only of a mirror that says shaped, for a format
   * Tisty does not know. The plugin keeps nothing between two pieces: Tisty cuts, joins and keeps.
   * Permission `mirror.in` (risky) or `mirror.out` (critical) or `mirror.obeyed` (critical) or
   * `mirror.runnable` (critical). Since 1.1.
   */
  "mirror.shape": { args: MirrorShapeArgs; value: Shaped };
}
