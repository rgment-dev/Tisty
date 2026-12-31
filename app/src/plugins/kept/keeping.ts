import type {
  Asked,
  Card,
  Class,
  Listed,
  PausedUpdate,
  Place,
  Provenance,
  Row,
  Warning,
} from "../../api/pluginKeeping";
import { PLUGIN_API_NEXT } from "../../featureFlags";
import { chainOf, fill, t, type Word } from "../../locales";
import { saidPlainly } from "../../refusal";

const capital = (part: string): string => part.charAt(0).toUpperCase() + part.slice(1);

const keyOf = (prefix: string, parts: string[]): string => prefix + parts.map(capital).join("");

const known = (key: string): key is Word => t(key as Word) !== key;

const WIDER: Readonly<Record<string, Word>> = PLUGIN_API_NEXT
  ? { "notices.show": "pluginCanNoticesShowAndRing", "ui.cards": "pluginCanCardsAnywhere" }
  : {};

export const canOf = (id: string): string => {
  const wider = WIDER[id];
  if (wider) return t(wider);
  const key = keyOf("pluginCan", id.split(/[.-]/));
  return known(key) ? t(key) : id;
};

/** What may go wrong with one that is given apart. */
export const riskSaid = (id: string): string | undefined => {
  const key = keyOf("pluginRisk", id.split(/[.-]/));
  return known(key) ? t(key) : undefined;
};

const diaryOnly = ({ reach }: Pick<Asked, "reach">): boolean =>
  reach === "diary" || (typeof reach === "object" && "type" in reach && reach.type === "diary");

const IN_THE_DIARY: Readonly<Record<string, Word>> = {
  "docs.private": "pluginCanDiaryRead",
  "docs.write": "pluginCanDiaryWrite",
};

const PROGRAMS = "device.programs";

/** What one that was asked for lets the plugin do; over the diary alone, or over some programs, said in full. */
export const canSaid = (asked: Pick<Asked, "id" | "reach">): string => {
  const { id, reach } = asked;
  if (id === PROGRAMS && typeof reach === "object" && "hosts" in reach)
    return fill("pluginProgramsHere", reach.hosts.join(", "));
  const word = diaryOnly(asked) ? IN_THE_DIARY[asked.id] : undefined;
  return word ? t(word) : canOf(asked.id);
};

export const CLASS_WORD: Record<Class, Word> = {
  minimal: "pluginClassMinimal",
  medium: "pluginClassMedium",
  risky: "pluginClassRisky",
  critical: "pluginClassCritical",
};

export const FROM_WORD: Record<Provenance, Word> = {
  loose: "pluginFromLoose",
  listed: "pluginFromListed",
  reviewed: "pluginFromReviewed",
  reviewedToChangeTisty: "pluginFromReviewedToChangeTisty",
};

interface Made {
  official: boolean;
  author: string;
  account?: string | null;
}

/** Who made it: the account it was published from, and beside it the name its author gives, which nobody checked. */
export const madeBy = ({ official, author, account }: Made): string => {
  if (official) return fill("pluginBy", account ?? author);
  const goesBy = fill("pluginGoesBy", author);
  if (!account) return capital(goesBy);
  const same = account.toLowerCase() === author.toLowerCase();
  return [fill("pluginBy", account), ...(same ? [] : [goesBy])].join(" · ");
};

const HEARD: Record<string, Word> = {
  tasks: "pluginHearTasks",
  docs: "pluginHearDocs",
  links: "pluginHearLinks",
  sync: "pluginHearSync",
  mirrors: "pluginHearMirrors",
  reviews: "pluginHearReviews",
};

const ABOUT_A_PERMISSION = new Set(["overCeiling", "notOffered", "warningUnread", "notYet"]);

export const refusedAs = (code: string, about?: string | null): string => {
  const key = keyOf("pluginNo", [code]);
  if (!known(key)) return saidPlainly({ code });
  const named = about && ABOUT_A_PERMISSION.has(code) ? canOf(about) : about;
  return fill(key, named ?? "");
};

export const troubleOf = (problem: unknown): string => {
  const refusal = problem as { code?: unknown; name?: unknown } | undefined;
  return typeof refusal?.code === "string"
    ? refusedAs(refusal.code, typeof refusal.name === "string" ? refusal.name : null)
    : saidPlainly(problem);
};

const TYPES: ReadonlyMap<string, Word> = new Map([
  ["diary", "diary"],
  ["ideas", "brainstorm"],
]);

export const typeSaid = (type: string): string => {
  const word = TYPES.get(type);
  return word ? t(word) : type;
};

// Each line has where the person signs in, where the key comes from and the hosts it goes to.
const accountHosts = (lines: readonly string[]): readonly string[] => [
  ...new Set(
    lines.flatMap((line) =>
      line
        .split(" ")
        .slice(1)
        .map((one) => (one.includes("://") ? new URL(one).host : one)),
    ),
  ),
];

export const reachSaid = (asked: Asked): string | undefined => {
  const reach = asked.reach;
  if (reach === "everything" || reach === "diary") return undefined;
  if (diaryOnly(asked) && asked.id in IN_THE_DIARY) return undefined;
  if (asked.id === PROGRAMS) return undefined;
  if ("root" in reach) return t("pluginReachAgents");
  if ("hosts" in reach && asked.id === "network.signIn")
    return fill("pluginAccountsOf", accountHosts(reach.hosts).join(", "));
  if ("hosts" in reach) return fill("pluginHosts", reach.hosts.join(", "));
  if ("event" in reach) return HEARD[reach.event] ? t(HEARD[reach.event]) : reach.event;
  if ("type" in reach) return fill("pluginReachType", typeSaid(reach.type));
  if ("list" in reach) return fill("pluginScopeSuggested", reach.list);
  return fill("pluginScopeSuggested", reach.folder);
};

// A plugin that named a place gets a real one picked by the person, never all of them.
export const mustPick = (asked: Asked): boolean =>
  asked.chosen !== null && asked.reach !== "everything";

export interface Leaving {
  readonly said: Word;
  /** The permission it is said under. */
  readonly under: string;
}

const SHEET_LEAVES: Leaving = { said: "pluginSheetLeaves", under: "ui.sheets-others" };
const LINK_LEAVES: Leaving = { said: "pluginLinkLeaves", under: "ui.open" };
const NETWORK = ["network.fetch", "network.site", "network.local", "network.signIn"] as const;
const READ_LEAVES: readonly Leaving[] = NETWORK.map((under) => ({
  said: "pluginReadLeaves",
  under,
}));

/** What is said when the permissions together let something of the person's leave this computer. */
export const leavingBy = (asked: readonly Pick<Asked, "id" | "ownLinks">[]): readonly Leaving[] => {
  const asks = (...ids: string[]) => asked.some((one) => ids.includes(one.id));
  const readsDocs = asks("docs.read", "docs.private");
  // A link may say what was read, in a document the plugin writes or in a text of its own.
  const links =
    (asks("ui.open") && asks("docs.write") && readsDocs) ||
    (asked.some((one) => one.ownLinks) && (readsDocs || asks("tasks.read")));
  const sent = readsDocs && READ_LEAVES.find(({ under }) => asks(under));
  return [
    ...(asks("ui.sheets-others") && asks(...NETWORK) ? [SHEET_LEAVES] : []),
    ...(links ? [LINK_LEAVES] : []),
    ...(sent ? [sent] : []),
  ];
};

/** What of that only holds once those are given too. */
export const leavingWith = (
  has: readonly Pick<Asked, "id" | "ownLinks">[],
  asked: readonly Pick<Asked, "id" | "ownLinks">[],
): readonly Leaving[] => {
  const already = leavingBy(has);
  return leavingBy([...has, ...asked]).filter((one) => !already.includes(one));
};

const suggested = (asked: Asked): string | undefined => {
  const reach = asked.reach;
  if (reach === "everything" || reach === "diary") return undefined;
  if ("list" in reach) return reach.list;
  if ("folder" in reach) return reach.folder;
  return undefined;
};

const leafOf = (name: string): string => name.split(" / ").pop() ?? name;

// A folder is shown by its path, so the suggested name may match its last part, when only one does.
export const firstPick = (asked: Asked, places: Place[]): string | undefined => {
  const named = suggested(asked)?.toLocaleLowerCase();
  if (!named) return undefined;
  const whole = places.find((place) => place.name.toLocaleLowerCase() === named);
  if (whole) return whole.id;
  const leaves = places.filter((place) => leafOf(place.name).toLocaleLowerCase() === named);
  return leaves.length === 1 ? leaves[0].id : undefined;
};

/** What a card says of itself in the language Tisty speaks, then in English, then in the manifest's words. */
export const saidOf = (card: Card, what: "name" | "description"): string =>
  chainOf()
    .map((tag) => card.locales?.[tag]?.[what])
    .find((one) => one !== undefined) ?? card[what];

/** What the person may mark as it is installed. */
export const markable = ({ optional }: Pick<Card, "optional">): Asked[] =>
  optional.filter((one) => !one.delicate);

export const taken = (card: Card, marked: readonly string[]): Asked[] =>
  markable(card).filter((one) => marked.includes(one.key));

export const basic = (asked: Asked): boolean => asked.class === "minimal" && !asked.chosen;

export const placed = (asked: Asked[], within: Record<string, string>): boolean =>
  asked.every((one) => !mustPick(one) || Boolean(within[one.key]));

export const kept = (asked: Asked[], within: Record<string, string>): Record<string, string> =>
  Object.fromEntries(
    asked.flatMap((one) => (one.chosen && within[one.key] ? [[one.key, within[one.key]]] : [])),
  );

export const allowing = (plugin: string, asked: Pick<Asked, "id" | "reach">): string => {
  const can = canSaid(asked);
  return fill("pluginAllowTitle", plugin, can.charAt(0).toLocaleLowerCase() + can.slice(1));
};

export const warnSaid = (warning: Warning): Word =>
  warning.class === "critical" ? "pluginWarnCritical" : "pluginWarnRisky";

export const warningFor = (official: boolean, asked: Asked): Warning | null =>
  !official && (asked.class === "risky" || asked.class === "critical")
    ? { class: asked.class, ids: [asked.id] }
    : null;

export const stoppedNow = (row: Row, paused: PausedUpdate | null): boolean =>
  row.stopped && row.standing === "ready" && !paused;

export const turnedOffNow = (row: Row, paused: PausedUpdate | null): boolean =>
  row.turnedOff === true && row.standing === "ready" && !paused;

export const withdrawnNow = (row: Row): Row["withdrawn"] =>
  row.standing === "ready" ? row.withdrawn : null;

export interface Shut {
  readonly state: Word;
  readonly urgent: boolean;
  readonly why: string;
}

const WITHDRAWN = {
  security: "pluginWithdrawnSecurity",
  terms: "pluginWithdrawnTerms",
} as const satisfies Record<NonNullable<Row["withdrawn"]>["reason"], Word>;

// It may ask for a version of the API that no Tisty ever had, so a newer Tisty is not the first thing to try.
const AHEAD = "apiAhead";

export const lackedBy = (row: Row): Asked[] =>
  row.standing === "short" ? row.off.filter((one) => one.required) : [];

/** Why this start left plugins out, naming the one it is laid on when only one could be. */
export const safeWhy = ({ all, suspect }: NonNullable<Listed["safe"]>): string => {
  if (suspect) return fill(all ? "pluginsHeldSuspect" : "pluginsSafeSuspect", suspect);
  return t(all ? "pluginsHeldWhy" : "pluginsSafeWhy");
};

/** Why this one is not open, in the words its settings give; nothing when it is, or when it only waits with the rest. */
export const shutFor = (row: Row, paused: PausedUpdate | null): Shut[] => {
  const withdrawn = withdrawnNow(row);
  const waits = (why: string): Shut => ({ state: "pluginPaused", urgent: false, why });
  return [
    ...(row.standing === "disabled" && row.why && !paused
      ? [waits(row.why === AHEAD ? t("pluginAheadHereWhy") : refusedAs(row.why, row.about))]
      : []),
    ...(row.standing === "short" && !paused
      ? [waits(fill("pluginShortWhy", lackedBy(row).map(canSaid).join(" · ")))]
      : []),
    ...(row.failed
      ? [{ state: "pluginFailed", urgent: true, why: t("pluginFailedWhy") } as const]
      : []),
    ...(paused ? [waits(fill("pluginPausedWhy", paused.version))] : []),
    ...(withdrawn ? [waits(fill(WITHDRAWN[withdrawn.reason], withdrawn.why))] : []),
    ...(turnedOffNow(row, paused)
      ? [{ state: "pluginTurnedOff", urgent: false, why: t("pluginTurnedOffWhy") } as const]
      : []),
    ...(stoppedNow(row, paused)
      ? [{ state: "pluginStopped", urgent: true, why: t("pluginStoppedWhy") } as const]
      : []),
  ];
};

/** Whether the switch of the community plugins lets it be: what comes with Tisty stays on without it. */
export const letBe = (row: Row, community: boolean): boolean => community || row.official;

/** Running, or about to with the next list: what its switch says. */
export const isOn = (row: Row, paused: PausedUpdate | null): boolean =>
  row.standing === "ready" &&
  !row.failed &&
  !row.stopped &&
  row.turnedOff !== true &&
  !row.withdrawn &&
  !paused;

/** Its switch does something: what waits for an answer or does not fit here is not mended by turning it on. */
export const mayTurn = (row: Row, paused: PausedUpdate | null): boolean =>
  row.standing === "ready" && !paused && (!row.failed || row.official);

/** What the button that turns one on says: again, unless it is off because the person turned it off. */
export const turnOnWord = (row: Row): Word =>
  row.turnedOff === true && !row.stopped && !row.failed && !row.withdrawn
    ? "pluginTurnOnNow"
    : "pluginTurnOn";

/** Whether it is one of Tisty's own, also while its files no longer say so and it goes without the mark. */
export const isOwn = (row: Row): boolean =>
  row.official || row.provenance === "reviewedToChangeTisty";

export const leftOutNow = (row: Row, paused: PausedUpdate | null): boolean =>
  row.failed && row.official && row.standing === "ready" && !paused;
