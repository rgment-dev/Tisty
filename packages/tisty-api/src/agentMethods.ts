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
} from "./args";
import type { HookLook, HookTried, ListOfHookListed } from "./hookCards";
import type { Answered } from "./shapes";

export interface AgentMethods {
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
   * @deprecated Since 1.1: use docs.create, with the header of the skill in its text.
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
}
