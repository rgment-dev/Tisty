import type { CardHere } from "../plugins/cards";
import { useHosted } from "../plugins/host";
import PluginCard from "../plugins/PluginCard";
import { saidPlainly } from "../refusal";
import { type Page, settledOn } from "./useProposal";

interface Props {
  readonly open: { readonly id: string; readonly file: string; readonly title: string };
  readonly page: Page;
  readonly card: CardHere;
  readonly writing: boolean;
  /** Another one, and the card is told to look again. */
  readonly stands: unknown;
  readonly onKept: (doc: { id: string; title: string }) => void;
  readonly onFailed: (name: string) => void;
}

const NO_PLACES: readonly string[] = [];

/** The card of the plugin the person has show a folder of theirs, over the words of a document in it. */
export default function GivenCard({ open, page, card, writing, stands, onKept, onFailed }: Props) {
  const { plugins } = useHosted();
  const { mounted, failed } = card;
  if (!mounted) return null;
  const { id, file, title } = open;
  const name = plugins.find((one) => one.id === mounted.plugin)?.name ?? mounted.plugin;
  return (
    <div className="lent-above given-above">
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
        onFailed={() => {
          failed();
          onFailed(name);
        }}
      />
    </div>
  );
}
