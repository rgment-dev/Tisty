// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type {
  FilesAddArgs,
  FilesForgetAsideArgs,
  FilesListArgs,
  FilesListAsideArgs,
  FilesPutBackArgs,
  FilesReadArgs,
  FilesSetAsideArgs,
  LinkedAskArgs,
  LinkedCheckArgs,
  LinkedGetArgs,
  LinkedListArgs,
  LinkedProposeArgs,
  LinkedResolveArgs,
  MirrorDropArgs,
  MirrorListArgs,
  MirrorPauseArgs,
  MirrorRunArgs,
  MirrorSetArgs,
  NetworkAskSiteArgs,
  NetworkFetchArgs,
  NetworkSignInArgs,
  PlacesAskArgs,
  PlacesListArgs,
  ProcessesDropArgs,
  ProcessesKeepArgs,
  ProcessesListArgs,
  ProcessesRunArgs,
} from "./args";
import type {
  Fetched,
  FileAdded,
  FileRead,
  FileSetAside,
  ListOfAsideCard,
  ListOfFileCard,
  ListOfMirrorCard,
  ListOfPlaceCard,
  MirrorRan,
  MirrorsSet,
  PlacesChosen,
  SignedIn,
  SiteGiven,
} from "./fileCards";
import type { ListOfScriptCard, ProcessEnded, ScriptsKept } from "./historyCards";
import type {
  LinkedApproved,
  LinkedChanged,
  LinkedList,
  LinkedText,
  ListOfLinkedStatus,
  Settled,
} from "./shapes";

export interface OutsideMethods {
  /**
   * Asks the person for files outside Tisty the manifest names, and waits for their answer. Once
   * for a click or a key in the view that asks, within a second, or while one of its commands runs;
   * a yes makes room for one more. It answers at once when there is nothing left to ask. A no
   * stands until Tisty opens again, and so does a name the person left out or took back. The plugin
   * learns which names it may use, never where they are. Permission `linked.status` (medium) or
   * `linked.read` (critical) or `linked.write` (critical) or `linked.resolve` (critical). Since
   * 1.0.
   * @deprecated Since 1.1: use places.ask.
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
   * @deprecated Since 1.1: use files.read, and secrets.pass for the passwords and keys it covers.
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
   * A change the person said no to is not asked for again, and after three noes in a row nothing
   * is, until the person runs a command of the plugin or Tisty opens again: both are answered as
   * declined. Permission `linked.write` (critical). Part of it needs `docs.read` (minimal) too.
   * Since 1.0.
   * @deprecated Since 1.1: use mirror.set to write, and mirror.drop with remove to take away.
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
   * Asks the person to run a script once on this computer. They read it whole every time, with what
   * it is sent, its variables and the folder it works in, and a yes is never remembered. When it
   * ends, or the plugin or Tisty does, Tisty ends what it started too, but for what steps out on
   * purpose. A password or a key in what it is sent is told to the person, who decides, and never
   * to the plugin. Permission `processes.run` (critical). Part of it needs `platform.wsl`
   * (critical) too. Since 1.0.
   */
  "processes.run": { args: ProcessesRunArgs; value: ProcessEnded };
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
}
