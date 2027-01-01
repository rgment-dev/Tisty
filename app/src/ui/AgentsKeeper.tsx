import { useCallback, useEffect, useRef, useState } from "react";
import {
  AGENTS_BROUGHT,
  AGENTS_CHANGED,
  AGENTS_FIRST,
  AGENTS_MORE,
  AGENTS_STAYED,
  AGENTS_SYNC,
  agentsEmpty,
  agentsLit,
  agentsLook,
  agentsPrint,
  agentsRoot,
  agentsRoots,
  agentsRound,
  agentsState,
  agentsTree,
  agentsTurn,
  inAgents,
  onlySwitchedOff,
  tistySkillsRound,
} from "../agentsSync";
import { agentsWslRound } from "../agentsWsl";
import { onTold } from "../api/events";
import { useDesk } from "../desk";
import { agentsKeys, show, useHidden } from "../hiding";
import { asksNow } from "../plugins/asking/asking";
import { useAgentsWork } from "../plugins/calls/agents/agentsWork";
import { saidPlainly } from "../refusal";
import { looked } from "../wslLooked";
import AgentsFirst from "./AgentsFirst";
import { useAgentsState } from "./AgentsMark";
import { waitingOf } from "./AgentsReview";

export { AGENTS_CHANGED, askAgents } from "../agentsSync";

const SETTLE_MS = 800;

type Asking = "first" | "more" | "stayed" | null;

export default function AgentsKeeper() {
  const { papers, here, setHere, papersChanged, setError } = useDesk();
  const [asking, setAsking] = useState<Asking>(null);
  // With nobody keeping the folder Tisty writes in no agent's file, so nothing is asked about them until somebody does.
  const works = useAgentsWork();

  const changed = useCallback(() => {
    papersChanged();
    window.dispatchEvent(new Event(AGENTS_CHANGED));
  }, [papersChanged]);

  // «Sync» needs this computer's yes, which only the first time asks for; syncing also means seen.
  const sync = useCallback(() => {
    agentsState()
      .then((state) => {
        if (agentsLit(state)) return;
        if (!onlySwitchedOff(state)) return setAsking("first");
        return agentsTurn(null, true).then((round) => {
          show(...agentsKeys(state.folder));
          changed();
          // What syncing finds on both sides, or left behind, is asked about at once.
          if (waitingOf(round).length > 0) setAsking((now) => now ?? "first");
        });
      })
      .catch((e) => setError(saidPlainly(e)));
  }, [changed, setError]);

  useEffect(() => {
    window.addEventListener(AGENTS_SYNC, sync);
    return () => window.removeEventListener(AGENTS_SYNC, sync);
  }, [sync]);

  useEffect(() => {
    window.addEventListener(AGENTS_BROUGHT, changed);
    return () => window.removeEventListener(AGENTS_BROUGHT, changed);
  }, [changed]);

  useEffect(() => {
    const first = () => setAsking("first");
    const more = () => setAsking("more");
    const stayed = () => setAsking("stayed");
    window.addEventListener(AGENTS_FIRST, first);
    window.addEventListener(AGENTS_MORE, more);
    window.addEventListener(AGENTS_STAYED, stayed);
    return () => {
      window.removeEventListener(AGENTS_FIRST, first);
      window.removeEventListener(AGENTS_MORE, more);
      window.removeEventListener(AGENTS_STAYED, stayed);
    };
  }, []);

  // Opening the app is when a new release reaches Tisty's own skills, with or without Agents.
  useEffect(() => {
    tistySkillsRound()
      .then(() => window.dispatchEvent(new Event(AGENTS_CHANGED)))
      .catch(() => undefined);
  }, []);

  // A distro already running when the window opens catches up once; a stopped one waits for a click.
  useEffect(() => {
    for (const name of looked()) agentsWslRound(name, false).catch(() => undefined);
  }, []);

  // An assistant's proposal changes no document the sidebar lists, so the log stirring is the only sign of it. A switch
  // may turn in another window, or with what goes on in the mirrors.
  useEffect(() => {
    const again = () => window.dispatchEvent(new Event(AGENTS_CHANGED));
    const heard = [onTold("stirred", again), onTold("agentsTurned", again)];
    return () => {
      for (const one of heard) one.then((off) => off()).catch(() => undefined);
    };
  }, []);

  const inside = inAgents(here, papers.folders);
  const root = agentsRoot(papers.folders)?.id;
  // Entering the folder is when what the agents have and Tisty does not is asked about, once each time.
  const entered = useRef<string | null>(null);
  useEffect(() => {
    if (!inside || !works) {
      entered.current = null;
      return;
    }
    if (entered.current === (root ?? null)) return;
    entered.current = root ?? null;
    agentsLook()
      .then((look) => {
        // Answered late, whoever already left is not asked elsewhere.
        if (look.asks && entered.current && !asksNow()) setAsking((now) => now ?? "first");
      })
      .catch(() => undefined);
  }, [inside, works, root]);
  const tree = agentsTree(papers.folders);
  // A hidden folder that syncs came from before hiding needed it unsynced; it shows again rather than write unseen.
  const stance = useAgentsState(root ?? null);
  const hidden = useHidden();
  const veiled = JSON.stringify(
    [...agentsKeys(root), ...tree].filter((key) => hidden.includes(key)),
  );
  useEffect(() => {
    const keys: string[] = JSON.parse(veiled);
    if (!works || keys.length === 0 || !stance || !agentsLit(stance)) return;
    // The state held may be from before hiding stopped the sync, so it is asked again.
    agentsState()
      .then((now) => agentsLit(now) && show(...keys))
      .catch(() => undefined);
  }, [veiled, stance, works]);
  const holds = papers.docs.some((one) => one.folder && tree.has(one.folder));
  // Only an AGENTS emptied while the window watched goes; one made or found empty stays.
  const held = useRef<string | null>(null);
  const leaving = useRef<string | null>(null);
  const letGo = useCallback(() => {
    agentsEmpty()
      .then((gone) => {
        if (!gone) return;
        leaving.current = null;
        if (inside) setHere(null);
        papersChanged();
      })
      .catch(() => undefined);
  }, [inside, setHere, papersChanged]);
  useEffect(() => {
    if (!root || !works) {
      held.current = null;
      leaving.current = null;
      return;
    }
    if (holds) {
      held.current = root;
      leaving.current = null;
      return;
    }
    if (held.current !== root) return;
    held.current = null;
    // The files its last rules wrote are asked about first; AGENTS goes once nothing waits.
    void agentsRound()
      .then((round) => {
        const waits = round
          ? waitingOf({
              both: round.both ?? [],
              loose: round.loose ?? [],
              unled: round.unled ?? [],
            })
          : [];
        if (waits.length === 0) return letGo();
        leaving.current = root;
        setAsking((now) => now ?? "first");
      })
      .catch(letGo);
  }, [root, holds, works, letGo]);

  // An AGENTS left empty still needs a round, and so does a second one arriving to be joined.
  const roots = agentsRoots(papers.folders)
    .map((one) => one.id)
    .join(",");
  const print = root ? `${roots}:${agentsPrint(papers.docs, papers.folders)}` : "";
  useEffect(() => {
    if (!print || !works) return;
    const later = window.setTimeout(() => {
      agentsRound()
        .then((round) => {
          // A rule taken out of AGENTS leaves its file behind, so the person is asked about it right away, unless a dialog a plugin opened is already asking.
          if (round?.loose?.some((one) => !one.stayed) && !asksNow())
            setAsking((now) => now ?? "first");
          window.dispatchEvent(new Event(AGENTS_CHANGED));
        })
        .catch((e) => setError(saidPlainly(e)));
    }, SETTLE_MS);
    return () => window.clearTimeout(later);
  }, [print, works, setError]);

  if (!asking || !works) return null;
  return (
    <AgentsFirst
      more={asking === "more"}
      stayed={asking === "stayed"}
      onClose={() => {
        setAsking(null);
        window.dispatchEvent(new Event(AGENTS_CHANGED));
        if (leaving.current === root && !holds) letGo();
      }}
      onChanged={changed}
    />
  );
}
