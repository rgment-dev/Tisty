import { agentsKept } from "../api/plugins";
import { tellAgentsWork } from "./calls/agents/agentsWork";

// Asked again before it answered, only the last answer counts. Unanswered, what was known stands.
let asked = 0;

export const seeAgentsWork = async (): Promise<void> => {
  asked += 1;
  const turn = asked;
  const said = await Promise.resolve()
    .then(() => agentsKept())
    .catch(() => null);
  if (turn === asked && typeof said === "boolean") tellAgentsWork(said);
};
