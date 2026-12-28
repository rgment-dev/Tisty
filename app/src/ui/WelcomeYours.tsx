import { useRef, useState } from "react";
import { t } from "../locales";
import Modal from "./Modal";
import PluginExploring from "./PluginExploring";
import { InviteDoors } from "./PluginsInvite";
import { Dots } from "./WelcomeAgents";

interface Props {
  readonly at: number;
  readonly steps: readonly string[];
  readonly onDone: () => void;
  /** Given when the welcome is shown again: it can be left, and nothing keeps it from going back. */
  readonly onBack?: () => void;
  readonly onClose?: () => void;
  readonly exploring: boolean;
  readonly onExploring: (exploring: boolean) => void;
}

export default function WelcomeYours({
  at,
  steps,
  onDone,
  onBack,
  onClose,
  exploring,
  onExploring,
}: Props) {
  const go = useRef<HTMLButtonElement>(null);
  const [said, setSaid] = useState<string>();
  const [trouble, setTrouble] = useState<string>();
  return (
    <>
      <Modal title={t("pluginsInvite")} first={go} onClose={onClose} closable>
        <Dots at={at} steps={steps} />
        <p className="mt-3 text-[12.5px] leading-relaxed text-soft">{t("pluginsInviteWhy")}</p>
        <div className="mt-4">
          <InviteDoors
            trouble={trouble}
            onTrouble={setTrouble}
            onExplore={() => {
              setSaid(undefined);
              setTrouble(undefined);
              onExploring(true);
            }}
          />
        </div>
        <p role="status" className="mt-2 text-[11.5px] text-soft empty:hidden">
          {said}
        </p>
        <div className="mt-6 flex items-center text-[11.5px]">
          {onBack && (
            <button type="button" onClick={onBack} className="text-faint hover:text-ink">
              {t("welcomeBack")}
            </button>
          )}
          <button
            ref={go}
            type="button"
            data-testid="welcome-start"
            onClick={onDone}
            className="ml-auto cursor-pointer rounded-[10px] bg-accent px-3.5 py-2 text-[13px] font-medium text-white hover:opacity-90"
          >
            {t(onClose ? "welcomeOver" : "welcomeAgentsGo")}
          </button>
        </div>
      </Modal>
      {exploring && (
        <PluginExploring
          onClose={() => onExploring(false)}
          onInstalled={setSaid}
          onTrouble={setTrouble}
        />
      )}
    </>
  );
}
