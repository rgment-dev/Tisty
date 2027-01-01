// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";
import type { Opened } from "tisty-api";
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

export interface TistyMethods extends Before.TistyMethods {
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
}
