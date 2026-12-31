import type { MountedCard } from "../api/pluginCards";
import { fill } from "../locales";
import { useHosted } from "../plugins/kept/opened";
import PluginCard from "../plugins/PluginCard";
import { saidPlainly } from "../refusal";
import { type Page, settledOn } from "./useProposal";

interface Props {
  readonly open: { readonly id: string; readonly file: string; readonly title: string };
  readonly page: Page;
  /** None where nobody draws one, or while the document is seen another way. */
  readonly mounted: MountedCard | null;
  readonly writing: boolean;
  /** The sheet of a plugin rolls by itself, so the card leaves it most of the room, and it stays if the card stops. */
  readonly tight?: boolean;
  /** Another one, and the card is told to look again. */
  readonly stands: unknown;
  readonly onKept: (doc: { id: string; title: string }) => void;
  readonly onFailed: (name: string) => void;
}

const NO_PLACES: readonly string[] = [];

/** The card of the plugin the person has show a folder of theirs, or a type, over a document of it. */
export default function GivenCard({
  open,
  page,
  mounted,
  writing,
  tight = false,
  stands,
  onKept,
  onFailed,
}: Props) {
  const { plugins } = useHosted();
  if (!mounted) return null;
  const { id, file, title } = open;
  const name = plugins.find((one) => one.id === mounted.plugin)?.name ?? mounted.plugin;
  return (
    <div className={`lent-above given-above${tight ? " max-h-2/5 shrink-0 overflow-y-auto" : ""}`}>
      <PluginCard
        file={file}
        mounted={mounted}
        locked={page.locked}
        editing={writing}
        rowsAbove={false}
        stands={String(stands)}
        places={NO_PLACES}
        onBefore={() => settledOn(page)}
        onWritten={() => {
          page
            .reread(file)
            .then(() => onKept({ id, title }))
            .catch((problem) => page.onError(saidPlainly(problem)));
        }}
        onMenu={() => undefined}
        onTrouble={(problem) => page.onError(saidPlainly(problem))}
        onFailed={() => {
          onFailed(name);
          if (tight) page.onError(fill("pluginCardStopped", name));
        }}
      />
    </div>
  );
}
