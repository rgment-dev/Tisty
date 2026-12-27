import { type ReactNode, useEffect, useState } from "react";
import type { SealRoom } from "../core";
import { weigh } from "../format";
import { fill, t } from "../locales";
import Modal from "./Modal";
import { mild, strong } from "./Rows";

export function Check({
  ok,
  why,
  act,
  children,
}: Readonly<{ ok: boolean; why?: string; act?: ReactNode; children: ReactNode }>) {
  return (
    <li className="flex gap-2">
      <span aria-hidden="true" className={`w-4 shrink-0 ${ok ? "text-hue-teal" : "text-urgent"}`}>
        {ok ? "✓" : "✕"}
      </span>
      <span className="min-w-0 flex-1">
        <span className="block">{children}</span>
        {why && <span className="block text-soft">{why}</span>}
      </span>
      {act}
    </li>
  );
}

export type Room = SealRoom | "unread" | null;

export function useRoom(ask: () => Promise<SealRoom>): { room: Room; roomy: boolean } {
  const [room, setRoom] = useState<Room>(null);
  useEffect(() => {
    ask()
      .then(setRoom)
      .catch(() => setRoom("unread"));
  }, [ask]);
  const roomy =
    room !== null && room !== "unread" && (room.free === null || room.free >= room.needed);
  return { room, roomy };
}

export function RoomCheck({
  room,
  roomy,
  provider,
}: Readonly<{ room: Room; roomy: boolean; provider: string }>) {
  if (room === null)
    return (
      <li>
        <span role="status" className="text-faint motion-safe:animate-pulse">
          {fill("sealRoomLooking", provider)}
        </span>
      </li>
    );
  if (room === "unread") return <Check ok={false}>{fill("sealRoomUnread", provider)}</Check>;
  return (
    <Check
      ok={roomy}
      why={
        room.free === null
          ? fill("sealRoomUnknown", provider, weigh(room.needed))
          : fill("sealRoomWhy", weigh(room.needed), weigh(room.free))
      }
    >
      {fill(roomy ? "sealRoomOk" : "sealRoomShort", provider)}
    </Check>
  );
}

export function BehindCheck({ behind }: Readonly<{ behind: string[] }>) {
  if (behind.length === 0) return <Check ok>{t("sealUpToDate")}</Check>;
  return behind.map((name) => (
    <Check key={name} ok={false} why={t("sealBehindWhy")}>
      {fill("sealBehindOne", name)}
    </Check>
  ));
}

export function BeforeTurn({
  title,
  lead,
  checks,
  know,
  go,
  ready,
  onClose,
  onGo,
}: Readonly<{
  title: string;
  lead: string;
  checks: ReactNode;
  know: ReactNode;
  go: string;
  ready: boolean;
  onClose: () => void;
  onGo: () => void;
}>) {
  return (
    <Modal title={title} wide onClose={onClose}>
      <p className="text-[12.5px] leading-relaxed text-soft">{lead}</p>
      <p className="mt-4 text-[11.5px] font-semibold text-faint uppercase">{t("sealBefore")}</p>
      <ul className="mt-2 flex flex-col gap-2 text-[12.5px]">{checks}</ul>
      <p className="mt-4 text-[11.5px] font-semibold text-faint uppercase">{t("sealKnow")}</p>
      {know}
      <div className="mt-4 flex flex-wrap justify-end gap-2">
        <button type="button" className={mild} onClick={onClose}>
          {t("sealNotNow")}
        </button>
        <button type="button" className={strong} disabled={!ready} onClick={onGo}>
          {go}
        </button>
      </div>
    </Modal>
  );
}
