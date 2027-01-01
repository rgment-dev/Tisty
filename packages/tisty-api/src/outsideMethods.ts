// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type {
  LinkedAskArgs,
  LinkedCheckArgs,
  LinkedGetArgs,
  LinkedListArgs,
  LinkedProposeArgs,
  LinkedResolveArgs,
  NetworkFetchArgs,
  ProcessesRunArgs,
} from "./args";
import type {
  Fetched,
  LinkedApproved,
  LinkedChanged,
  LinkedList,
  LinkedText,
  ListOfLinkedStatus,
  ProcessEnded,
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
   * Sends a request to a host the person approved. Tisty sends it, since a frame reaches nothing by
   * itself. A redirect is followed only to another approved host, and with a secret only to its
   * own: to any other, the answer is the redirect itself, with its location. One that fails may
   * have reached the host all the same, so think before sending it again. Permission
   * `network.fetch` (risky). Since 1.0.
   */
  "network.fetch": { args: NetworkFetchArgs; value: Fetched };
  /**
   * Asks the person to run a script once on this computer. They read it whole every time, and a yes
   * is never remembered. It reads no input and runs in an empty folder of its own. When it ends, or
   * the plugin or Tisty does, Tisty ends what it started too, but for what steps out on purpose.
   * Permission `processes.run` (critical). Since 1.0.
   */
  "processes.run": { args: ProcessesRunArgs; value: ProcessEnded };
}
