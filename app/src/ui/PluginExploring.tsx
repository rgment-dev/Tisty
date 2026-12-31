import { useEffect, useState } from "react";
import { type Card, type Places, pluginForget, pluginPlaces } from "../api/pluginKeeping";
import { fill } from "../locales";
import { troubleOf } from "../plugins/kept/keeping";
import { reopened } from "../plugins/running/health";
import PluginExplorer from "./PluginExplorer";
import PluginInstall from "./PluginInstall";

interface Props {
  readonly onClose: () => void;
  readonly onInstalled: (said: string) => void;
  readonly onTrouble: (said: string) => void;
}

/** The directory over whatever is open, with what one of them asks for before it is installed. */
export default function PluginExploring({ onClose, onInstalled, onTrouble }: Props) {
  const [card, setCard] = useState<Card | null>(null);
  const [places, setPlaces] = useState<Places | null>(null);
  useEffect(() => {
    pluginPlaces()
      .then(setPlaces)
      .catch(() => undefined);
  }, []);
  const again = () => reopened().catch((problem) => onTrouble(troubleOf(problem)));
  return (
    <div className="tisty-own contents">
      <PluginExplorer
        waits={card !== null}
        onClose={onClose}
        onCard={setCard}
        onPaused={() => void again()}
      />
      {card && (
        <PluginInstall
          card={card}
          places={places}
          onClose={() => {
            setCard(null);
            void pluginForget().catch(() => undefined);
          }}
          onInstalled={(name) => {
            onInstalled(fill("pluginInstalled", name));
            onClose();
            void again();
          }}
        />
      )}
    </div>
  );
}
