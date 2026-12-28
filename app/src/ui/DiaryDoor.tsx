import { useEffect, useState } from "react";
import { askBarred, lookAtDoor, REACHES, turnDoor, useDiaryDoor } from "../diaryDoor";
import { fill, t } from "../locales";
import { stored, useStored } from "../stored";
import Glyph from "./Glyph";
import Menu from "./Menu";

const SAID = {
  open: { label: "diaryOpen", why: "diaryOpenWhy" },
  ask: { label: "diaryAsks", why: "diaryAsksWhy" },
  closed: { label: "diaryHidden", why: "diaryHiddenWhy" },
} as const;

const told = stored("tisty.diaryDoorTold", (said) => ({ seen: said.seen === true }));

/** Said once on each computer, while the diary is open: who reads it and where it is closed. */
function Told() {
  const { seen } = useStored(told);
  if (seen) return null;
  return (
    <div
      role="note"
      className="order-last flex basis-full items-center justify-end gap-x-3 text-soft"
    >
      <span className="min-w-0">{fill("diaryDoorTold", t("diaryOpen"))}</span>
      <button
        type="button"
        onClick={() => told.put({ seen: true })}
        className="shrink-0 rounded-md px-2 py-1 text-accent hover:bg-hover"
      >
        {t("gotIt")}
      </button>
    </div>
  );
}

interface Props {
  readonly onError: (problem: unknown) => void;
}

export default function DiaryDoor({ onError }: Props) {
  const policy = useDiaryDoor();
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  useEffect(() => {
    lookAtDoor().catch(() => undefined);
  }, []);
  if (!policy) return null;
  const reach = policy.agents;
  const open = reach === "open";
  const asksLater = reach === "ask" ? null : askBarred(policy);
  return (
    <>
      <button
        type="button"
        aria-haspopup="menu"
        aria-expanded={at !== null}
        onClick={(event) => {
          const box = event.currentTarget.getBoundingClientRect();
          setAt(at ? null : { x: box.left, y: box.bottom + 4 });
        }}
        title={t(SAID[reach].why)}
        className={`flex shrink-0 items-center gap-1.5 rounded-md px-2 py-1 hover:bg-hover ${
          open ? "text-accent" : "text-soft"
        }`}
      >
        <Glyph name={open ? "unlocked" : "lock"} className="h-[13px] w-[13px]" />
        {t(SAID[reach].label)}
        <Glyph name="chevron" className="h-3 w-3 text-faint" />
      </button>
      {at && (
        <Menu
          at={at}
          label={t("agentsDiary")}
          choices={REACHES.map(([one, word]) => ({
            key: one,
            label: t(word),
            on: reach === one,
            off: one === "ask" && asksLater !== null,
            onPick: () => void turnDoor(one).catch(onError),
          }))}
          foot={asksLater}
          onClose={() => setAt(null)}
        />
      )}
      {open && <Told />}
    </>
  );
}
