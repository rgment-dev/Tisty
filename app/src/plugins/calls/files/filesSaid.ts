import { whenLabel, wholeStamp } from "../../../format";
import { fill, locale, t } from "../../../locales";
import type { AsideCard, FileCard } from "../../kept/types";

type Told = Omit<FileCard, "mediaSaid" | "sizeSaid" | "changedSaid">;

const UNITS = ["byte", "kilobyte", "megabyte", "gigabyte", "terabyte"] as const;
const STEP = 1_000;

export function sizeSaid(bytes: number): string {
  let size = bytes;
  let unit = 0;
  while (Math.round(size) >= STEP && unit < UNITS.length - 1) {
    size /= STEP;
    unit += 1;
  }
  return new Intl.NumberFormat(locale(), {
    style: "unit",
    unit: UNITS[unit],
    unitDisplay: unit === 0 ? "long" : "short",
    maximumFractionDigits: size < 10 && unit > 0 ? 1 : 0,
  }).format(size);
}

const KINDS = {
  audio: "fileKindAudio",
  image: "fileKindImage",
  text: "fileKindText",
  video: "fileKindVideo",
} as const;

export function mediaSaid(name: string, media: string): string {
  const at = name.lastIndexOf(".");
  const ending = at < 0 ? "" : name.slice(at + 1).toUpperCase();
  if (!ending) return t("fileKindNone");
  const [family = ""] = media.split("/");
  return fill(KINDS[family as keyof typeof KINDS] ?? "fileKindOther", ending);
}

// Many files are older than this year, and a day alone would pass for one of it.
export function changedSaid(iso: string, now = new Date()): string {
  const at = new Date(iso);
  return at.getFullYear() === now.getFullYear()
    ? whenLabel({ at: iso, has_time: true, tz: "", floating: false }, now)
    : wholeStamp(at);
}

const said = (one: Told): FileCard => ({
  ...one,
  mediaSaid: mediaSaid(one.name, one.media),
  sizeSaid: sizeSaid(one.bytes),
  changedSaid: one.changedAt && changedSaid(one.changedAt),
});

/** Each file of a list, with its size, its date and its type said to the person. */
export const filesSaid = (value: unknown): unknown => {
  const list = value as { items: readonly Told[] };
  return { ...list, items: list.items.map(said) };
};

/** Each piece set aside, with its date said to the person. */
export const asideSaid = (value: unknown): unknown => {
  const list = value as { items: readonly AsideCard[] };
  return {
    ...list,
    items: list.items.map((one) => ({ ...one, asideSaid: changedSaid(one.asideAt) })),
  };
};
