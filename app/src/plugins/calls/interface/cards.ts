import { useCallback, useEffect, useState } from "react";
import { type MountedCard, pluginCard } from "../../../api/pluginCards";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { stored } from "../../../stored";
import { useFolderWays } from "../../kept/folderWays";
import { offered } from "../../kept/offered";
import { official, useHosted } from "../../kept/opened";
import { FOLDER, useSheetWays, useWaysRead } from "../../kept/sheets";
import { CHOSEN, isOf, OF_TYPE, type Stands } from "../../kept/stands";
import { cardFell } from "./around";

const MOST_HEIGHTS = 200;

const heights = stored("tisty.cards", (said) =>
  Object.fromEntries(
    Object.entries(said).filter(
      (one): one is [string, number] => typeof one[1] === "number" && one[1] >= 0,
    ),
  ),
);

type Whose = Pick<MountedCard, "plugin" | "card">;

const placeOf = ({ plugin, card }: Whose, file: string) => `${plugin}/${card}/${file}`;

export const heightOf = (whose: Whose, file: string): number =>
  heights.current()[placeOf(whose, file)] ?? 0;

// The last ones kept stay: a document not opened in a long time only moves once when it is.
export function keepHeight(whose: Whose, file: string, height: number) {
  const place = placeOf(whose, file);
  const { [place]: was, ...others } = heights.current();
  if (was === height) return;
  const kept = Object.entries(others).slice(1 - MOST_HEIGHTS);
  heights.put({ ...Object.fromEntries(kept), [place]: height });
}

const PROPOSAL = "proposal";
const READS_CHANGES = "agents.resolve";

/** Whether the card that stands over a document tells by itself that a change of an assistant waits in it. */
export const drawsProposal = (mounted: Whose | null, plugins: readonly OpenPlugin[]): boolean => {
  const owner = plugins.find((one) => one.id === mounted?.plugin);
  // Without that permission it cannot read the change, whatever it says.
  if (!owner?.granted.includes(READS_CHANGES)) return false;
  const card = offered(owner).cards?.find((one) => one.id === mounted?.card);
  return card?.shows?.includes(PROPOSAL) ?? false;
};

/** Whether the document under that card opens to be read. While it is not known which card comes, any that says so counts. */
export const opensReading = (card: Lent, plugins: readonly OpenPlugin[]): boolean => {
  const { mounted, waiting } = card;
  const all = plugins.flatMap((one) =>
    (offered(one).cards ?? []).map((card) => ({ plugin: one.id, card })),
  );
  if (waiting) return all.some(({ card }) => card.reading);
  return all.some(
    ({ plugin, card }) => plugin === mounted?.plugin && card.id === mounted.card && card.reading,
  );
};

const bringing = (plugins: readonly OpenPlugin[]) =>
  plugins.filter((one) => (offered(one).cards ?? []).length > 0);

type Lent = Pick<CardHere, "mounted" | "waiting">;

export interface CardHere {
  readonly mounted: MountedCard | null;
  // Until it is known, what a plugin would take the place of is not drawn, so it never comes and goes.
  readonly waiting: boolean;
  /** Whether it is known who draws it, or that nobody does. */
  readonly known: boolean;
  /** Its page failed, and it is not drawn until the person asks for it `again`. */
  readonly fell: boolean;
  readonly failed: () => void;
  readonly again: () => void;
}

export function useCardHere(file: string, stamp: string): CardHere {
  const { plugins, loaded } = useHosted();
  const all = bringing(plugins);
  const any = all.length > 0;
  const ways = useSheetWays();
  const { chosen } = useFolderWays();
  const way = ways.find((one) => one.kind === FOLDER);
  const read = useWaysRead(plugins);
  const taken = way ? way.plugin !== undefined : all.some(official) || (any && !read);
  const [held, setHeld] = useState<{ file: string; mounted: MountedCard | null } | null>(null);
  const [fell, setFell] = useState<{ file: string; plugins: readonly OpenPlugin[] } | null>(null);
  useEffect(() => {
    if (!any || !file) return;
    let live = true;
    const answer = (mounted: MountedCard | null) => {
      if (live) setHeld({ file, mounted });
    };
    pluginCard(file).then(answer, () => answer(null));
    return () => {
      live = false;
    };
  }, [any, file, stamp, plugins, ways, chosen]);
  const answered = held !== null && held.file === file;
  const failed = useCallback(() => setFell({ file, plugins }), [file, plugins]);
  const again = useCallback(() => setFell(null), []);
  // Tried again once the open plugins are another list, as when Tisty puts one of its own back.
  const down = fell !== null && fell.file === file && fell.plugins === plugins;
  useEffect(() => (down ? cardFell(file) : undefined), [down, file]);
  return {
    mounted: any && answered && !down ? held.mounted : null,
    waiting: file !== "" && (taken || !loaded) && !answered && !down,
    known: (loaded && !any) || answered || down,
    fell: down,
    failed,
    again,
  };
}

const bringsOf = (one: OpenPlugin, root: Stands) =>
  (offered(one).cards ?? []).filter((card) => isOf(card, root));

/** The card over a common document: of the folder the person gives a plugin, or of its type. Asked for only where some plugin brings one. */
export function useGivenCard(file: string, stamp: string): CardHere {
  const { plugins } = useHosted();
  const { chosen } = useFolderWays();
  const roots: readonly Stands[] = chosen.length > 0 ? [CHOSEN, OF_TYPE] : [OF_TYPE];
  const some = plugins.some((one) => roots.some((root) => bringsOf(one, root).length > 0));
  const here = useCardHere(some ? file : "", stamp);
  const { mounted } = here;
  const owner = plugins.find((one) => one.id === mounted?.plugin);
  const its = owner ? roots.flatMap((root) => bringsOf(owner, root)) : [];
  const isIts = its.some((one) => one.id === mounted?.card);
  return isIts ? here : { ...here, mounted: null };
}
