import { rekeyFinish, type SealShown, sealingWipe } from "../core";
import { fill, perCount, t } from "../locales";
import type { Run, Word } from "./Card";
import { DANGERS, type Danger } from "./dangers";
import type { KeyLeft } from "./useKeyLeft";
import { ZoneButtons } from "./Zone";

// Google keeps these files where a person cannot reach them, so what is left goes another way there.
const wipedSaid = (left: number, late: boolean, hidden: boolean) => {
  if (left === 0) return "sealWiped";
  if (late) return "sealWipedLate";
  return hidden ? "sealWipedLeftHidden" : "sealWipedLeft";
};

export default function SealExits({
  shown,
  keyLeft,
  provider,
  held,
  wiping,
  setWiping,
  run,
  tell,
  look,
  onUnseal,
  ask,
}: Readonly<{
  shown: SealShown;
  keyLeft: KeyLeft;
  provider: string;
  held: boolean;
  wiping: boolean;
  setWiping: (wiping: boolean) => void;
  run: Run;
  tell: (word?: Word) => void;
  look: () => void;
  onUnseal: () => void;
  ask: (danger: Danger) => Promise<boolean>;
}>) {
  const during = <T,>(work: () => Promise<T>) => {
    setWiping(true);
    return work().finally(() => {
      setWiping(false);
      look();
    });
  };
  const wipe = async () => {
    if (!(await ask(DANGERS.wipe(provider)))) return;
    run(
      "sealWipe",
      () => during(sealingWipe),
      ({ gone, left, late }) => {
        const said = wipedSaid(left, late, shown.cloud === "google");
        tell({ card: "sealing", text: fill(said, String(gone), String(left)) });
      },
    );
  };
  const wipeOld = async () => {
    if (!(await ask(DANGERS.rekeyWipe()))) return;
    run(
      "rekeyWipe",
      () => during(rekeyFinish),
      (gone) => tell({ card: "sealing", text: perCount("rekeyWiped", gone) }),
    );
  };
  const unseal = async () => {
    if (await ask(DANGERS.unseal(provider))) onUnseal();
  };

  return (
    <ZoneButtons
      exits={[
        (Boolean(shown.plainLeft) || (wiping && !shown.turned)) && {
          row: "sealWipe",
          which: "sealWipe",
          why: t("sealWipeWhy"),
          label: t("sealWipe"),
          onPress: () => void wipe(),
          disabled: held || wiping,
        },
        Boolean(keyLeft) && {
          row: "rekeyWipe",
          which: "rekeyWipe",
          why: fill(keyLeft === "unread" ? "rekeyWipeUnread" : "rekeyWipeWhy", provider),
          label:
            typeof keyLeft === "number" ? perCount("rekeyWipeFiles", keyLeft) : t("carefulWipeGo"),
          onPress: () => void wipeOld(),
          disabled: held || wiping,
        },
        !shown.turned && {
          row: "sealOff",
          which: "sealOff",
          why: t("sealOffWhy"),
          label: t("sealOff"),
          onPress: () => void unseal(),
          disabled: held || wiping,
        },
      ]}
    />
  );
}
