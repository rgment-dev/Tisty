import { call, Refused } from "../../sdk/bridge.ts";
import { type Answer, answerOf } from "../core/answer.ts";
import type { Settings } from "../core/settings.ts";

// The last ones to change, so one that gets the label later is among them.
const QUERY = `query ($owner: String!, $name: String!, $label: String!) {
  repository(owner: $owner, name: $name) {
    pullRequests(
      states: OPEN
      labels: [$label]
      first: 100
      orderBy: { field: UPDATED_AT, direction: DESC }
    ) {
      nodes { number title url }
    }
  }
}`;

/** Asks GitHub for the open pull requests with the label. Tisty adds the token: this code never has it. */
export async function askGitHub({ owner, name, label }: Settings): Promise<Answer> {
  try {
    const said = await call("network.fetch", {
      url: "https://api.github.com/graphql",
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ query: QUERY, variables: { owner, name, label } }),
      secret: { as: "bearer", setting: "token" },
    });
    return answerOf(said);
  } catch (error) {
    if (!(error instanceof Refused)) throw error;
    if (error.why === "failed" || error.why === "timeout") return { trouble: "offline" };
    // There is no token, or it was saved for another host.
    if (error.why === "unfit") return { trouble: "settings" };
    throw error;
  }
}
