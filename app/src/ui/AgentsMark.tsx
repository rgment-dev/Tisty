import { useCallback, useEffect, useRef, useState } from "react";
import {
  AGENTS_CHANGED,
  type AgentsStage,
  type AgentsState,
  agentsRoot,
  agentsStage,
  agentsState,
  isAgentsFolder,
} from "../agentsSync";
import type { Folded, Papers } from "../api/documents";
import { painted } from "./Hue";

// Only whether each assistant's folder exists, so it may ask before the person ever said yes; without a folder AGENTS is off anyway.
export function useAgentsState(root: string | null): AgentsState | null {
  const [state, setState] = useState<AgentsState | null>(null);
  const asked = useRef(0);
  const ask = useCallback(() => {
    const turn = ++asked.current;
    agentsState()
      .then((now) => turn === asked.current && setState(now))
      .catch(() => turn === asked.current && setState(null));
  }, []);
  useEffect(() => {
    if (root) ask();
  }, [ask, root]);
  useEffect(() => {
    if (!root) return;
    window.addEventListener(AGENTS_CHANGED, ask);
    return () => window.removeEventListener(AGENTS_CHANGED, ask);
  }, [ask, root]);
  return root ? state : null;
}

// What the folder of Agents is stored with, which is also the purple of Diagrams: only another one was chosen for it.
const STORED = "purple";

type Coloured = Pick<Folded, "parent" | "icon" | "name" | "color">;

/// Any folder in its colour, and Agents in its coral unless it was given another.
export const folderPaint = (one: Coloured): string =>
  isAgentsFolder(one) && (one.color ?? STORED) === STORED ? "text-hue-coral" : painted(one.color);

/// The colour of the folder a plugin keeps shows only while it syncs: the hue it gives, or the folder's own.
export const agentsPaint = (stage: AgentsStage | null, one: Coloured, hue?: string): string => {
  if (stage !== "syncs") return "text-faint";
  return hue ? painted(hue) : folderPaint(one);
};

export interface AgentsSeen {
  root: string | null;
  stance: AgentsState | null;
  stage: AgentsStage | null;
}

export function useAgentsStage(papers: Pick<Papers, "folders">): AgentsSeen {
  const root = agentsRoot(papers.folders)?.id ?? null;
  const stance = useAgentsState(root);
  return {
    root,
    stance,
    stage: agentsStage(root, stance),
  };
}
