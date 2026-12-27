import { AGENTS_CHANGED } from "./agentsSync";
import {
  type AgentChange,
  type AgentChangeKind,
  agentAgree,
  agentApprove,
  agentChange,
  agentDiscard,
  agentSettle,
  hookRegister,
} from "./api/linkedFiles";

export type { AgentChange, AgentChangeKind } from "./api/linkedFiles";

/** What the person chose in the window that shows a change. */
export type ChangeSaid = "approve" | "register" | "discard";

/** The change was approved, and the hook could not be registered here after it. */
export class NotRegistered extends Error {
  constructor(readonly why: unknown) {
    super("not registered");
  }
}

export const changeWaiting = (file: string, kind: AgentChangeKind): Promise<AgentChange | null> =>
  agentChange(file, kind);

const approved = (change: AgentChange): Promise<unknown> => {
  if (change.kind === "apart") return agentSettle(change.file);
  if (change.kind === "unagreed") return agentAgree(change.file, change.print);
  return agentApprove(change.file, change.print, change.over);
};

/** Does what the person chose over what the window showed them: the core refuses it when either moved since. */
export async function settleChange(change: AgentChange, said: ChangeSaid): Promise<void> {
  try {
    if (said === "discard") {
      await agentDiscard(change.file, change.print);
      return;
    }
    await approved(change);
    if (said === "register")
      await hookRegister(change.file, change.print).catch((why) => {
        throw new NotRegistered(why);
      });
  } finally {
    window.dispatchEvent(new Event(AGENTS_CHANGED));
  }
}
