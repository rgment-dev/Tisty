import { useState } from "react";
import { ASSISTANTS } from "../agentsSync";
import type { Drafted, DraftWhom } from "../draftSettling";
import { triggerSaid } from "../hookWords";
import { fill, t, type Word } from "../locales";
import type { HookEvent, HookTools } from "../userHooks";
import { clientNamed } from "../who";

const KIND_WORD: Record<Drafted["kind"], Word> = {
  rule: "agentDraftRule",
  skill: "agentDraftSkill",
  hook: "agentDraftHook",
  memory: "agentDraftMemory",
};

const assistantSaid = (assistant: string | null): string | null => {
  if (assistant === null) return null;
  if (assistant === "global") return t("agentDraftAssistantGlobal");
  if (assistant === "codex") return t("agentDraftAssistantShared");
  return ASSISTANTS.find(([id]) => id === assistant)?.[1] ?? assistant;
};

export const whomSaid = (whom: DraftWhom): string =>
  [t(whom.here ? "agentDraftWhomHere" : "agentDraftWhomEvery"), assistantSaid(whom.assistant)]
    .filter(Boolean)
    .join(" · ");

const blockedSaid = (whom: DraftWhom): string | null =>
  whom.blocked && fill(whom.blocked.code as Word, whom.blocked.said);

/** Which of the ones a draft may be for is chosen: the one its assistant meant, until the person picks another. */
export function useWhom(draft: Drafted) {
  const first = draft.whoms.findIndex((one) => one.suggested);
  const [picked, pick] = useState(Math.max(first, 0));
  const whom = draft.whoms[picked];
  const may = draft.fits && whom !== undefined && !whom.blocked;
  return { whom, picked, pick, may };
}

export const draftNamed = (draft: Drafted): string => fill(KIND_WORD[draft.kind], draft.name);

export const draftSaid = (draft: Drafted): string => {
  const what = draftNamed(draft);
  const by = clientNamed(draft.via);
  return by ? fill("agentDraftBy", by, what) : fill("agentDraftSomeone", what);
};

/** All a draft would make, and for whom: what the person reads before they answer. */
export function DraftFacts({
  draft,
  chosen,
}: Readonly<{ draft: Drafted; chosen: ReturnType<typeof useWhom> }>) {
  const { whom, picked, pick } = chosen;
  const hook = draft.kind === "hook";
  const blocked = whom ? blockedSaid(whom) : null;
  return (
    <>
      <p className="mt-1 text-soft">{t(hook ? "agentDraftHookLead" : "agentDraftLead")}</p>
      {!draft.fits && <p className="mt-1 text-hue-amber">{t("agentDraftUnfitSaid")}</p>}
      {hook && draft.hook && (
        <div className="mt-2 rounded-md border border-hue-amber/40 bg-hue-amber/10 px-2.5 py-1.5">
          <p className="font-medium text-hue-amber">{t("agentDraftHookFront")}</p>
          <p className="mt-0.5">
            {triggerSaid({
              event: draft.hook.event as HookEvent,
              tools: draft.hook.tools as HookTools,
              timeout: draft.hook.timeout,
              agents: [...draft.hook.agents],
            })}
          </p>
        </div>
      )}
      {draft.whoms.length > 0 && (
        <label className="mt-2 flex flex-wrap items-center gap-2">
          <span className="font-medium">{t("agentDraftWhom")}</span>
          <select
            value={picked}
            onChange={(e) => pick(Number(e.target.value))}
            className="rounded-md border border-line bg-paper px-2 py-0.5"
          >
            {draft.whoms.map((one, at) => (
              <option key={`${one.here}-${one.assistant ?? ""}`} value={at}>
                {whomSaid(one)}
                {one.suggested ? ` ${t("agentDraftSuggested")}` : ""}
              </option>
            ))}
          </select>
        </label>
      )}
      {whom && whom.lands.length > 0 && (
        <p className="mt-1 text-soft">
          {t("agentDraftLands")} <code>{whom.lands.join(", ")}</code>
        </p>
      )}
      {blocked && <p className="mt-1 text-hue-amber">{blocked}</p>}
      {(whom?.files ?? draft.files).map((one) => (
        <div key={one.path} className="mt-2">
          <p className="font-mono text-[11.5px] text-faint">{one.path}</p>
          <pre className="mt-0.5 max-h-80 overflow-auto rounded-md bg-paper px-2.5 py-1.5 font-mono text-[11.5px] whitespace-pre-wrap">
            {one.text}
          </pre>
        </div>
      ))}
    </>
  );
}
