import { pluginHistoryYes } from "../../../api/plugins";
import { askPerson, oneAtATime, type WriteAsked } from "../../asking/asking";
import { called } from "../../kept/called";
import type { Family } from "../../kept/family";
import { handless } from "../../kept/gesture";
import type { Methods, Waiting } from "../../kept/method";
import { saidEnough, saidNo, saidNoTo, saidYes } from "../../kept/noes";
import { BridgeRefusal } from "../../kept/refusal";
import type { Settled } from "../../kept/types";

const RESTORE_METHOD = "history.restore";
const GET_METHOD = "history.get";
const COMPARE_METHOD = "history.compare";

type Shown = Omit<WriteAsked, "kind" | "plugin">;
type Looked =
  { readonly said: Settled } | ({ readonly ticket: string; readonly print: string } & Shown);

// What the person said yes to and was not done, told as Rust's own refusal of it.
const undone = (problem: unknown): BridgeRefusal =>
  new BridgeRefusal(
    (problem as { code?: unknown } | null)?.code === "changed" ? "changed" : "failed",
  );

const DECLINED: Settled = { answer: "declined", things: [], print: null, review: null };

/** Going back is the person's: the plugin names the version, and hears how it ended. */
export const history: Family = (plugin, hand) => {
  const restored = async (
    args: unknown,
    signal?: AbortSignal,
    waiting: Waiting = (asked) => asked,
  ): Promise<Settled> => {
    const claim = await hand.claimToAsk();
    if (!claim) throw handless();
    if (saidEnough(plugin)) return DECLINED;
    const looked = (await called(plugin.id, RESTORE_METHOD, args, signal)) as Looked;
    if ("said" in looked) return looked.said;
    const { ticket, print, ...shown } = looked;
    if (saidNoTo(plugin, print)) return DECLINED;
    if (!claim()) throw handless();
    let ended = DECLINED;
    let failed: unknown;
    await waiting(
      askPerson(
        { ...shown, kind: "write", plugin: plugin.name, from: plugin },
        async () => {
          try {
            ended = await pluginHistoryYes(plugin.id, args, ticket);
            failed = undefined;
          } catch (problem) {
            failed = problem;
            throw problem;
          }
        },
        signal,
      ),
    );
    if (ended.answer === "done") {
      saidYes(plugin);
      hand.agreed();
      return ended;
    }
    if (!signal?.aborted) {
      saidNo(plugin, print, failed !== undefined);
      hand.refused();
    }
    if (failed !== undefined) throw undone(failed);
    return ended;
  };
  // Tisty may have to ask before it hands over a password, so these two could wait for the person. Neither asks yet.
  const told =
    (name: string): Methods[string]["run"] =>
    (args, signal) =>
      called(plugin.id, name, args, signal);
  const methods: Methods = {
    [GET_METHOD]: { permission: "history.read", run: told(GET_METHOD) },
    [COMPARE_METHOD]: { permission: "", free: true, run: told(COMPARE_METHOD) },
    [RESTORE_METHOD]: {
      permission: RESTORE_METHOD,
      patient: true,
      run: (args, signal, waiting) => oneAtATime(plugin.id, () => restored(args, signal, waiting)),
    },
  };
  return methods;
};
