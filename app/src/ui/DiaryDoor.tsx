import { useEffect, useState } from "react";
import { type DiaryReach, diaryPolicy, diaryPolicySet } from "../api/documents";
import { t } from "../locales";
import Glyph from "./Glyph";

const SAID = {
  open: { label: "diaryOpen", why: "diaryOpenWhy" },
  ask: { label: "diaryAsks", why: "diaryAsksWhy" },
  closed: { label: "diaryHidden", why: "diaryHiddenWhy" },
} as const;

interface Props {
  /** Goes up as what is kept changes, here or on another computer. */
  readonly fresh: number;
  readonly onError: (problem: unknown) => void;
}

export default function DiaryDoor({ fresh, onError }: Props) {
  const [reach, setReach] = useState<DiaryReach | null>(null);
  useEffect(() => {
    if (fresh < 0) return;
    let live = true;
    diaryPolicy()
      .then((now) => live && setReach(now.agents))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [fresh]);
  if (!reach) return null;
  const open = reach === "open";
  const turn = () => {
    diaryPolicySet(open ? "closed" : "open")
      .then((now) => setReach(now.agents))
      .catch(onError);
  };
  return (
    <button
      type="button"
      aria-pressed={open}
      onClick={turn}
      title={t(SAID[reach].why)}
      className={`flex shrink-0 items-center gap-1.5 rounded-md px-2 py-1 hover:bg-hover ${
        open ? "text-accent" : "text-soft"
      }`}
    >
      <Glyph name={open ? "unlocked" : "lock"} className="h-[13px] w-[13px]" />
      {t(SAID[reach].label)}
    </button>
  );
}
