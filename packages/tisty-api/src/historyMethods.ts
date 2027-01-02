// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type {
  ActivityGetArgs,
  DraftsDropArgs,
  DraftsGetArgs,
  DraftsHoldArgs,
  DraftsSaveArgs,
  HistoryCompareArgs,
  HistoryGetArgs,
  HistoryKeepArgs,
  HistoryListArgs,
  HistoryRestoreArgs,
  ReviewsDropArgs,
  ReviewsListArgs,
  ReviewsOpenArgs,
  ReviewsOutcomeArgs,
  ReviewsProposeArgs,
} from "./args";
import type {
  Activities,
  Compared,
  DraftCard,
  ListOfDraftCard,
  ListOfReviewCard,
  ListOfVersionCard,
  ReviewOpened,
  ReviewOutcome,
  ThingRead,
} from "./historyCards";
import type { Settled } from "./shapes";

export interface HistoryMethods {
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
   * reviews.read. A file that waits in a mirror of the plugin is compared by its review, as its
   * document would say it, once the plugin was told of that review. Next to a document that a
   * mirror of the plugin keeps in it, a file is compared without the header the mirror puts there.
   * All but loose words are compared with their passwords and keys covered, so a password or key
   * that changed is not told. No permission. Part of it needs `history.read` (risky) and
   * `docs.read` (minimal) and `docs.private` (risky) and `files.read` (risky) and `mirror.in`
   * (risky) and `reviews.propose` (minimal) and `reviews.read` (medium) too. Since 1.1.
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
}
