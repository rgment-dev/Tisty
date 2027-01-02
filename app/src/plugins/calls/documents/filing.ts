import { pluginAgentsWrite, pluginDocsShown } from "../../../api/plugins";
import { pluginCallLeft } from "../../../api/reviews";
import { reviewsChanged } from "../../../reviewSettling";
import { type AgentsAsked, askPerson, LeftOut, oneAtATime } from "../../asking/asking";
import type { Family } from "../../kept/family";
import { type Claim, handless } from "../../kept/gesture";
import type { Method, Methods, Waiting } from "../../kept/method";
import { saidEnough, saidNo, saidNoTo, saidYes } from "../../kept/noes";
import { BridgeRefusal, refused } from "../../kept/refusal";
import type {
  DocAgreed,
  DocsCreateArgs,
  DocsMoveArgs,
  DocsSetFieldsArgs,
  Settled,
} from "../../kept/types";

type Answer = "done" | "declined";
type Wrote = {
  readonly id?: string | null;
  readonly print?: string | null;
  readonly docs?: readonly string[];
};

// Of a list of documents Tisty names each one, and the print of what the only one says now.
const settled =
  (docs: (args: unknown) => readonly string[]) =>
  (args: unknown, answer: Answer, wrote?: Wrote): Settled => ({
    answer,
    things: answer === "done" ? docs(args).map((doc) => ({ doc })) : [],
    print: wrote?.print ?? null,
    review: null,
  });

const agreed =
  (named: (args: unknown) => string) =>
  (args: unknown, answer: Answer, wrote?: Wrote): DocAgreed => ({
    answer,
    id: wrote?.id ?? named(args),
    print: wrote?.print ?? "",
    things: [],
    entry: null,
    review: null,
  });

// Of a list of new ones Tisty names each, and none of them apart.
const made = (args: unknown, answer: Answer, wrote?: Wrote): DocAgreed => ({
  ...agreed(() => "")(args, answer, (args as DocsCreateArgs).items ? undefined : wrote),
  things: (args as DocsCreateArgs).items ? (wrote?.docs ?? []).map((doc) => ({ doc })) : [],
});

// The calls that may touch a document an assistant obeys, and how each one says how it ended.
const ASKS = {
  "docs.setFields": settled((args) => (args as DocsSetFieldsArgs).items.map(({ id }) => id)),
  "docs.move": settled((args) => (args as DocsMoveArgs).ids),
  "docs.create": made,
  "docs.append": agreed((args) => (args as { readonly id: string }).id),
} as const;
type Asks = keyof typeof ASKS;

const PROPOSE = "reviews.propose";
const SHOWN_FIRST = "agentDocShownFirst";

type Looked =
  | { readonly kind: "settled" }
  | ({ readonly ticket: string; readonly print: string } & Omit<AgentsAsked, "plugin">);

const shownFirst = (problem: unknown) =>
  problem instanceof BridgeRefusal && problem.reason?.code === SHOWN_FIRST;

// What the person said yes to and was not done, told as Rust's own refusal of it.
const undone = (problem: unknown): BridgeRefusal =>
  new BridgeRefusal(
    (problem as { code?: unknown } | null)?.code === "changed" ? "changed" : "failed",
  );

type DoorOf = (plugin: string, name: string) => Method | undefined;

export const filing =
  (doorOf: DoorOf): Family =>
  (plugin, hand) => {
    const asked = async (
      method: Asks,
      args: unknown,
      claim: Claim | undefined,
      signal: AbortSignal | undefined,
      waiting: Waiting,
    ): Promise<Settled | DocAgreed> => {
      const ends = ASKS[method];
      const declined = ends(args, "declined");
      if (saidEnough(plugin)) return declined;
      // Spent before Rust looks, so one gesture never tells the plugin how several would end.
      if (!claim?.()) {
        if (!plugin.granted.includes(PROPOSE)) throw handless();
        // With nobody there to ask it waits, and the plugin hears no more than that.
        const { answer, review } = await pluginCallLeft(plugin.id, method, args).catch(refused);
        if (answer === "done") return ends(args, answer);
        reviewsChanged();
        return { ...declined, answer, review };
      }
      const looked = (await pluginDocsShown(plugin.id, method, args).catch(refused)) as Looked;
      if (looked.kind === "settled") return ends(args, "done");
      const { ticket, print, ...shown } = looked;
      if (saidNoTo(plugin, print)) return declined;
      let ended: Settled | DocAgreed | undefined;
      let failed: unknown;
      const write = async () => {
        const written = await pluginAgentsWrite(plugin.id, ticket).catch((problem: unknown) => {
          failed = problem;
          throw problem;
        });
        failed = undefined;
        ended = ends(args, "done", written);
        if (written.left.length > 0) throw new LeftOut(written.left);
      };
      await waiting(askPerson({ ...shown, plugin: plugin.name, from: plugin }, write, signal));
      if (ended) {
        saidYes(plugin);
        hand.agreed();
        return ended;
      }
      if (!signal?.aborted) {
        saidNo(plugin, print, failed !== undefined);
        hand.refused();
      }
      if (failed !== undefined) throw undone(failed);
      return declined;
    };
    // Tisty writes most of them by itself, and says of the rest that the person has to be shown them first.
    const asking = (name: Asks, door: Method): Method => ({
      ...door,
      run: async (args, signal, waiting = (one) => one, typed) => {
        const claim = hand.claimToAsk();
        try {
          return await door.run(args, signal, waiting, typed);
        } catch (problem) {
          if (!shownFirst(problem)) throw problem;
        }
        return oneAtATime(plugin.id, async () => asked(name, args, await claim, signal, waiting));
      },
    });
    const methods: Methods = Object.fromEntries(
      (Object.keys(ASKS) as Asks[]).flatMap((name) => {
        const door = doorOf(plugin.id, name);
        return door ? [[name, asking(name, door)] as const] : [];
      }),
    );
    return methods;
  };
