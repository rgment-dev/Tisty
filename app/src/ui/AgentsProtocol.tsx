import { useCallback, useEffect, useState } from "react";
import { pluginsListed } from "../api/pluginKeeping";
import {
  type TalkAgent,
  type TalkAgents,
  talkAgentOn,
  talkAgents,
  talkAgentsOn,
} from "../api/talkAgents";
import { fill, t, type Word } from "../locales";
import { saidPlainly } from "../refusal";
import AgentsProtocolForm, { type Talker } from "./AgentsProtocolForm";
import type { Run, Word as Told } from "./Card";
import { Knob, Line, mild } from "./Rows";
import { held as isHeld, type Working } from "./working";

interface Props {
  busy: Working;
  quietly: Run;
  fail: (word?: Told) => void;
}

const TALKS = "talks.open";

/** The plugins that ask to talk with an agent, given that permission or not. */
const talkersNow = async (): Promise<Talker[]> => {
  const { plugins } = await pluginsListed();
  const asks = plugins.filter((one) => [...one.granted, ...one.off].some((it) => it.id === TALKS));
  return asks.map(({ id, name }) => ({ id, name }));
};

/** Whether the plugins may write to it or only the person, and why. */
const whoWrites = ({ program, asks, plugins }: TalkAgent): Word => {
  if (program === null) return "talkAgentGone";
  if (asks === null) return "talkAgentUntried";
  if (!asks) return "talkAgentAsksNot";
  return plugins.length > 0 ? "talkAgentWrites" : "talkAgentAsks";
};

export default function AgentsProtocol({ busy, quietly, fail }: Props) {
  const [now, setNow] = useState<TalkAgents>();
  const [talkers, setTalkers] = useState<Talker[]>();
  const [writing, setWriting] = useState<TalkAgent | "new">();
  const held = isHeld(busy, "talkAgents");

  const look = useCallback(
    () =>
      talkAgents()
        .then(setNow)
        .catch((e: unknown) => fail({ card: "talkAgents", text: saidPlainly(e) })),
    [fail],
  );
  useEffect(() => {
    void look();
    talkersNow()
      .then(setTalkers)
      .catch(() => setTalkers([]));
  }, [look]);

  if (writing) {
    return (
      <AgentsProtocolForm
        agent={writing === "new" ? undefined : writing}
        talkers={talkers ?? []}
        onClose={() => setWriting(undefined)}
        onKept={() => {
          setWriting(undefined);
          void look();
        }}
      />
    );
  }

  if (now && !now.here) {
    return (
      <section className="mb-3 rounded-[10px] border border-hair px-4 py-1 [&>[data-line]]:border-b-0">
        <Line row="talkAgents" why={t("talkAgentsNotHere")} which="talkAgents" />
      </section>
    );
  }

  const users = (agent: TalkAgent) => {
    if (agent.plugins.length === 0) return t("talkAgentUnused");
    // Any that holds the leave is told, by its id when its name is not known.
    const named = (id: string) => talkers?.find((one) => one.id === id)?.name ?? id;
    return talkers && fill("talkAgentUsedBy", agent.plugins.map(named).join(", "));
  };
  return (
    <section className="mb-3 rounded-[10px] border border-hair px-4 py-1 [&>[data-line]:last-child]:border-b-0">
      <Line row="talkAgents" why={t("talkAgentsWhy")} which="talkAgents">
        <Knob
          on={now?.on === true}
          label={t("talkAgents")}
          disabled={held || !now}
          onPress={() => quietly("talkAgents", () => talkAgentsOn(!now?.on), look)}
        />
      </Line>
      {now?.on && (
        <>
          <ul>
            {now.agents.map((agent) => (
              <li
                key={agent.id}
                className="flex items-center gap-4 border-b border-hair py-2.5"
                aria-label={agent.name}
              >
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[13px] font-medium">{agent.name}</span>
                  <span className="mt-px block truncate font-mono text-[11.5px] text-soft">
                    {[agent.command, ...agent.args].join(" ")}
                  </span>
                  <span
                    className={`mt-1 block text-[11.5px] leading-snug ${
                      agent.program === null ? "text-urgent" : "text-soft"
                    }`}
                  >
                    {t(whoWrites(agent))}
                  </span>
                  <span className="block text-[11.5px] leading-snug text-faint">
                    {users(agent)}
                  </span>
                </span>
                <button
                  type="button"
                  disabled={held}
                  aria-label={fill("talkAgentEditNamed", agent.name)}
                  onClick={() => setWriting(agent)}
                  className={mild}
                >
                  {t("talkAgentEdit")}
                </button>
                <Knob
                  on={agent.on}
                  label={agent.name}
                  disabled={held}
                  onPress={() =>
                    quietly("talkAgents", () => talkAgentOn(agent.id, !agent.on), look)
                  }
                />
              </li>
            ))}
          </ul>
          <div className="flex items-center gap-4 py-2.5">
            <span className="min-w-0 flex-1 text-[12.5px] leading-snug text-faint">
              {now.agents.length === 0 && t("talkAgentsNone")}
            </span>
            <button type="button" onClick={() => setWriting("new")} className={mild}>
              {t("talkAgentAdd")}
            </button>
          </div>
        </>
      )}
    </section>
  );
}
