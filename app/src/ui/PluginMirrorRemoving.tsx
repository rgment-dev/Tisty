import { type ReactElement, useRef, useState } from "react";
import type { Kept } from "../api/pluginKeeping";
import { type MirrorRemoval, pluginMirrorRemoval, pluginMirrorRemove } from "../api/pluginMirrors";
import { t } from "../locales";
import type { Question } from "../plugins/asking/asking";
import { saidPlainly } from "../refusal";
import { Ticked } from "./MendAsk";
import MirrorUndoneAsking from "./MirrorUndoneAsking";

interface Props {
  readonly id: string;
  readonly kept: Kept;
  readonly mirror: string;
  readonly first: MirrorRemoval;
  readonly onClose: () => void;
  readonly onRemoved: () => void;
}

function Removing({ id, kept: { row }, mirror, first, onClose, onRemoved }: Props) {
  const [shown, setShown] = useState(first);
  const [looking, setLooking] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const [spent, setSpent] = useState(false);
  const acting = useRef(false);

  const turn = (remove: boolean) => {
    setLooking(true);
    setTrouble(undefined);
    pluginMirrorRemoval(id, mirror, remove)
      .then(setShown)
      .catch((problem) => setTrouble(saidPlainly(problem)))
      .finally(() => setLooking(false));
  };

  const from = { id, provenance: row.provenance };
  const asked = { kind: "undone", plugin: row.name, from, shown } as const;
  const question: Question = {
    asked,
    no: () => {
      if (!acting.current) onClose();
    },
    yes: async () => {
      acting.current = true;
      try {
        await pluginMirrorRemove(id, shown.sheet);
      } catch (problem) {
        setSpent(true);
        throw problem;
      } finally {
        acting.current = false;
      }
      onRemoved();
    },
  };
  return (
    <MirrorUndoneAsking
      asked={asked}
      question={question}
      title={t("pluginMirrorsRemoveTitle")}
      waits={looking}
    >
      {shown.mayTake && !spent && (
        <div className="mt-4">
          <Ticked
            on={shown.removes}
            onTurn={(on) => !looking && !acting.current && turn(on)}
            label={t("pluginMirrorsRemoveFiles")}
          >
            {t("pluginMirrorsRemoveFilesWhy")}
          </Ticked>
          {trouble && (
            <p role="alert" className="mt-1 text-urgent">
              {trouble}
            </p>
          )}
        </div>
      )}
    </MirrorUndoneAsking>
  );
}

/** Asks the person before a mirror goes, with what would come of it. */
export function useMirrorRemoving(
  id: string,
  kept: Kept,
  onRemoved: () => void,
): {
  readonly ask: (mirror: string) => void;
  readonly looking: boolean;
  readonly trouble?: string;
  readonly dialog: ReactElement | null;
} {
  const [asked, setAsked] = useState<{ mirror: string; first: MirrorRemoval } | null>(null);
  const [looking, setLooking] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const ask = (mirror: string) => {
    setLooking(true);
    setTrouble(undefined);
    pluginMirrorRemoval(id, mirror, false)
      .then((first) => setAsked({ mirror, first }))
      .catch((problem) => setTrouble(saidPlainly(problem)))
      .finally(() => setLooking(false));
  };
  const dialog = asked && (
    <Removing
      id={id}
      kept={kept}
      {...asked}
      onClose={() => setAsked(null)}
      onRemoved={() => {
        setAsked(null);
        onRemoved();
      }}
    />
  );
  return { ask, looking, trouble, dialog };
}
