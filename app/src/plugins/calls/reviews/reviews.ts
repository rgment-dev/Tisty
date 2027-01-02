import { clashShown } from "../../../api/clashes";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { pluginReviewMade } from "../../../api/reviews";
import { callWaiting, takeCall } from "../../../callSettling";
import { type ChangeSaid, changeWaiting, settleChange } from "../../../changeSettling";
import { agentsDrafts, draftApprove, draftDiscard } from "../../../draftSettling";
import { reviewShown, reviewsChanged } from "../../../reviewSettling";
import { type Answer, type Asked, askPerson, oneAtATime } from "../../asking/asking";
import { called } from "../../kept/called";
import type { Family } from "../../kept/family";
import { handless } from "../../kept/gesture";
import type { Methods, Waiting } from "../../kept/method";
import { saidEnough, saidNo, saidYes } from "../../kept/noes";
import { BridgeRefusal } from "../../kept/refusal";
import type { ReviewLeaning, ReviewOpened, ReviewsOpenArgs } from "../../kept/types";

const OPEN_METHOD = "reviews.open";
const PROPOSE_METHOD = "reviews.propose";
const DROP_METHOD = "reviews.drop";

type Opening =
  | { readonly waits: "proposed"; readonly review: string }
  | { readonly waits: "call"; readonly review: string }
  | { readonly waits: "change"; readonly file: string; readonly print: string }
  | { readonly waits: "draft"; readonly id: string; readonly print: string }
  | { readonly waits: "clash"; readonly review: string };

const DECLINED: ReviewOpened = { answer: "declined", things: [] };

const LEANS = { take: "approve", leave: "discard", merge: null } as const;

interface Question {
  readonly asked: Asked;
  act(marked: readonly string[]): Promise<void>;
  /** The document that came out of the draft of an agent, which only its yes tells. */
  made?(): string | null;
}

const nothing = async () => undefined;

const moved = () => new BridgeRefusal("changed");

async function questionOf(
  plugin: OpenPlugin,
  opening: Opening,
  suggest: ReviewLeaning | null,
): Promise<Question | null> {
  const by = { plugin: plugin.name, from: plugin };
  const leaning = suggest && LEANS[suggest];
  if (opening.waits === "proposed") {
    const review = await reviewShown(opening.review);
    return { asked: { ...by, kind: "review", review, leaning: suggest }, act: nothing };
  }
  if (opening.waits === "call") {
    const call = await callWaiting(opening.review);
    if (!call) return null;
    // Whoever opens it may not be whoever asks for it.
    const from = { id: call.plugin, provenance: call.provenance };
    return { asked: { plugin: call.by, from, kind: "call", call }, act: () => takeCall(call) };
  }
  if (opening.waits === "clash") {
    const clash = await clashShown(opening.review);
    return { asked: { ...by, kind: "clash", clash, leaning: suggest }, act: nothing };
  }
  if (opening.waits === "change") {
    const found = await changeWaiting(opening.file, "proposal");
    if (found?.print !== opening.print) throw moved();
    // A yes to the words of a hook registers it nowhere: that is asked for on its own.
    const change = { ...found, registers: null, unregistered: null };
    return {
      asked: { ...by, kind: "change", change, leaning },
      act: ([said]) => settleChange(change, said as ChangeSaid),
    };
  }
  const draft = (await agentsDrafts()).find((one) => one.id === opening.id);
  if (draft?.print !== opening.print) throw moved();
  let made: string | null = null;
  return {
    asked: {
      ...by,
      kind: "draft",
      draft,
      leaning,
      settle: async (whom) => {
        if (whom) made = (await draftApprove(draft, whom)).id;
        else await draftDiscard(draft);
      },
    },
    act: nothing,
    made: () => made,
  };
}

/** Deciding is the person's: the plugin names what waits, and hears only that it was opened. */
export const reviews: Family = (plugin, hand) => {
  const opened = async (
    args: unknown,
    signal?: AbortSignal,
    waiting: Waiting = (asked) => asked,
  ): Promise<ReviewOpened> => {
    const claim = await hand.claimToAsk();
    if (!claim) throw handless();
    if (saidEnough(plugin)) return DECLINED;
    const opening = (await called(plugin.id, OPEN_METHOD, args, signal)) as Opening;
    const { review, suggest } = args as ReviewsOpenArgs;
    const question = await questionOf(plugin, opening, suggest ?? null);
    if (!claim()) throw handless();
    if (!question) {
      claim.back();
      return { answer: "done", things: [] };
    }
    const settled: Answer = await waiting(askPerson(question.asked, question.act, signal));
    if (settled) {
      saidYes(plugin);
      hand.agreed();
    } else if (!signal?.aborted) {
      // Left for later: the same opens again the next time they press it.
      saidNo(plugin, []);
      hand.refused();
    }
    // Nothing of it stops the plugin from knowing that it was opened.
    const things = await pluginReviewMade(plugin.id, review, question.made?.() ?? null).catch(
      () => [],
    );
    return { answer: "done", things };
  };
  const told =
    (name: string): Methods[string]["run"] =>
    async (args, signal) => {
      const said = await called(plugin.id, name, args, signal);
      reviewsChanged();
      return said;
    };
  const methods: Methods = {
    [PROPOSE_METHOD]: { permission: PROPOSE_METHOD, run: told(PROPOSE_METHOD) },
    [DROP_METHOD]: { permission: PROPOSE_METHOD, run: told(DROP_METHOD) },
    [OPEN_METHOD]: {
      permission: PROPOSE_METHOD,
      beside: ["reviews.read", "mirror.in", "mirror.out"],
      patient: true,
      run: (args, signal, waiting) => oneAtATime(plugin.id, () => opened(args, signal, waiting)),
    },
  };
  return methods;
};
