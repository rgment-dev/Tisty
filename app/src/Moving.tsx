import { getCurrentWindow } from "@tauri-apps/api/window";
import { type ReactNode, useEffect, useState } from "react";
import { windowFronted } from "./api/app";
import { type Along, onTold } from "./api/events";
import { weigh } from "./format";
import { adopt, fill, t } from "./locales";

const Notice = ({ title, why, children }: { title: string; why: string; children: ReactNode }) => (
  <main data-tauri-drag-region className="flex h-screen flex-col justify-center gap-3 px-6">
    <h1 className="text-[13px] font-semibold">{title}</h1>
    <p className="text-[12.5px] leading-relaxed text-soft">{why}</p>
    {children}
  </main>
);

const Reading = () => (
  <Notice title={t("readingTitle")} why={t("readingWhy")}>
    <div
      role="progressbar"
      aria-label={t("readingTitle")}
      className="h-1.5 overflow-hidden rounded-full bg-hover"
    >
      <div className="h-full w-1/3 rounded-full bg-accent motion-safe:animate-pulse" />
    </div>
  </Notice>
);

export default function Moving() {
  const [asked] = useState(() => new URLSearchParams(window.location.search));
  useState(() => adopt(asked.get("locale") ?? undefined));
  useEffect(() => {
    if (asked.has("front")) void windowFronted();
    else if (asked.has("seen")) void getCurrentWindow().show();
  }, [asked]);
  return asked.has("reading") ? <Reading /> : <Carrying />;
}

function Carrying() {
  const [along, setAlong] = useState<Along | null>(null);

  useEffect(() => {
    const off = onTold("moving", ({ payload }) => setAlong(payload));
    return () => {
      void off.then((stop) => stop());
    };
  }, []);

  const share = along && along.whole > 0 ? Math.min(1, along.done / along.whole) : 0;

  return (
    <Notice title={t("movingTitle")} why={t("movingWhy")}>
      <div
        role="progressbar"
        aria-label={t("movingTitle")}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(share * 100)}
        className="h-1.5 overflow-hidden rounded-full bg-hover"
      >
        <div className="h-full bg-accent" style={{ width: `${share * 100}%` }} />
      </div>
      <p className="text-[11.5px] text-faint">
        {along ? fill("movingAlong", weigh(along.done), weigh(along.whole)) : t("movingStarting")}
      </p>
    </Notice>
  );
}
