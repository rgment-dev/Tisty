import { useState } from "react";
import { openLink } from "../core";
import { t } from "../locales";
import { saidPlainly } from "../refusal";
import { mild } from "./Rows";

interface GuideProps {
  readonly said: string;
  readonly className?: string;
  /** What kept it from opening; nothing while it is tried again. */
  readonly onTrouble: (text?: string) => void;
}

/** Opens the guide for whoever makes a plugin, in the language spoken when it has one. */
export function AuthorsGuide({
  said,
  className = "rounded-md text-accent hover:underline",
  onTrouble,
}: GuideProps) {
  const open = () => {
    onTrouble();
    openLink(t("pluginsAuthorsAt")).catch((e) => onTrouble(saidPlainly(e)));
  };
  return (
    <button type="button" onClick={open} className={className}>
      {said} <span aria-hidden="true">↗</span>
    </button>
  );
}

interface DoorsProps {
  readonly trouble?: string;
  readonly onTrouble: (text?: string) => void;
  readonly onExplore: () => void;
}

export function InviteDoors({ trouble, onTrouble, onExplore }: DoorsProps) {
  return (
    <>
      <div className="flex flex-wrap items-center gap-2">
        <AuthorsGuide
          said={t("pluginsCreate")}
          className={`${mild} text-ink`}
          onTrouble={onTrouble}
        />
        <button type="button" onClick={onExplore} className={mild}>
          {t("pluginsExplore")}
        </button>
      </div>
      {trouble && (
        <p role="alert" className="mt-1.5 text-[11.5px] text-urgent">
          {trouble}
        </p>
      )}
    </>
  );
}

export default function PluginsInvite({ onExplore }: { readonly onExplore: () => void }) {
  const [trouble, setTrouble] = useState<string>();
  return (
    <section
      aria-label={t("pluginsInvite")}
      className="mt-3 border-t border-hair pt-2.5 text-[11.5px] leading-relaxed text-soft"
    >
      <p className="text-[13px] font-semibold text-ink">{t("pluginsInvite")}</p>
      <p className="mb-2">{t("pluginsInviteWhy")}</p>
      <InviteDoors trouble={trouble} onTrouble={setTrouble} onExplore={onExplore} />
    </section>
  );
}
