import { frontLines } from "tisty-editor/read";
import { agentDo, type Place } from "./api/linkedFiles";
import { valuesIn } from "./front";

export {
  type AgentDoc,
  type AgentKind,
  type Agreeing,
  agentAgree,
  agentApprove,
  agentDiscard,
  agentDoc,
  agentSettle,
  agentTake,
  type Backup,
  type Hand,
  type Here,
  type NamedDoc,
  type OwnFront,
  type Place,
  type Proposal,
  type Said,
  type Theirs,
  type Whose,
  type Wrote,
} from "./api/linkedFiles";

const LEVEL = /^[a-z0-9-]{1,40}$/;
const KINDS = new Set(["rule", "skill", "memory", "hook"]);
const FLAGS = new Set(["crlf", "as-is", "bom", "open-end"]);
const ON_COMPUTER = /^on-[a-z0-9_]{1,48}$/;
const BARRED = /[\\:,[\]"'#\p{Cc}]/u;
const NAME_BYTES = 400;

const nameFits = (name: string): boolean =>
  name !== "" &&
  new TextEncoder().encode(name).length <= NAME_BYTES &&
  !BARRED.test(name) &&
  name.trim() === name &&
  name.split("/").every((step) => step !== "" && step !== "." && step !== "..");

// The same test the core makes, so a stray `agent:` never holds a page for an answer that cannot come.
export const carded = (body: string): boolean => {
  const [address = "", ...flags] = valuesIn(body, "agent") ?? [];
  const [level = "", kind = "", ...name] = address.split("/");
  return (
    LEVEL.test(level) &&
    KINDS.has(kind) &&
    nameFits(name.join("/")) &&
    flags.every((one) => FLAGS.has(one) || ON_COMPUTER.test(one)) &&
    flags.filter((one) => ON_COMPUTER.test(one)).length <= 1
  );
};

export const agentHead = (body: string): string => {
  const held = carded(body) ? frontLines(body) : null;
  if (!held) return "";
  let at = body.startsWith("\uFEFF") ? 1 : 0;
  for (const _ of held) {
    const next = body.indexOf("\n", at);
    if (next < 0) return body;
    at = next + 1;
  }
  return body.slice(0, at);
};
export const agentHeld = (file: string, at: string, backup: number | null): Promise<string> =>
  agentDo(file, at, { do: "held", backup }).then((text) => text ?? "");

export const touched = (place: Place): boolean =>
  place.said.state === "outside" || place.said.state === "both" || place.said.state === "unproven";
