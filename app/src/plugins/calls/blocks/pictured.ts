import { BridgeRefusal } from "../../kept/refusal";
import type { FileRead } from "../../kept/types";

// The two kinds Rust cannot draw come as the file itself, which no plugin may get: only what is drawn of it here.
export const FILE = /^data:image\/(?:svg\+xml|avif);base64,/;
const PNG = "data:image/png;base64,";
const PREVIEW = 640;
const WITHIN_MS = 4_000;
const PIXELS_AT_MOST = 40_000_000;

const inTime = (work: Promise<void>): Promise<void> =>
  new Promise((done, failed) => {
    const late = setTimeout(() => failed(new Error("late")), WITHIN_MS);
    work.then(done, failed).finally(() => clearTimeout(late));
  });

// An image runs no script and asks for nothing outside itself, and the file never joins the page.
export async function pixelsOf(file: string, across: number): Promise<string | null> {
  return (await pixelsAt(file, across))?.made ?? null;
}

interface Made {
  readonly made: string;
  /** How wide the file says it is. */
  readonly wide: number;
  readonly width: number;
  readonly height: number;
}

/** The same, with its sizes. */
export async function pixelsAt(file: string, across: number): Promise<Made | null> {
  const image = new Image();
  image.src = file;
  await inTime(image.decode());
  const wide = image.naturalWidth || across;
  const tall = image.naturalHeight || across;
  const vector = file.startsWith("data:image/svg");
  if (!vector && wide * tall > PIXELS_AT_MOST) return null;
  const longest = across / Math.max(wide, tall);
  const scale = vector ? longest : Math.min(1, longest);
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(wide * scale));
  canvas.height = Math.max(1, Math.round(tall * scale));
  const brush = canvas.getContext("2d");
  if (!brush) return null;
  brush.drawImage(image, 0, 0, canvas.width, canvas.height);
  const made = canvas.toDataURL("image/png");
  if (!made.startsWith(PNG)) return null;
  return { made, wide, width: canvas.width, height: canvas.height };
}

export async function drawnHere(said: unknown): Promise<unknown> {
  const image = (said as { image?: unknown } | null)?.image;
  if (typeof image !== "string" || !FILE.test(image)) return said;
  const made = await pixelsOf(image, PREVIEW).catch(() => null);
  return made === null ? null : { image: made };
}

/** The same for a file that was read as a preview: drawn, or refused, and never handed over as it is. */
export async function fileDrawn(read: FileRead): Promise<FileRead> {
  const { content } = read;
  if (content.form !== "preview") return read;
  const file = `data:${content.media};base64,${content.bytes}`;
  if (!FILE.test(file)) return read;
  const drawn = await pixelsAt(file, PREVIEW).catch(() => null);
  if (!drawn) throw new BridgeRefusal("unfit");
  const { made, width, height } = drawn;
  const bytes = made.slice(PNG.length);
  return { ...read, content: { form: "preview", bytes, media: "image/png", width, height } };
}
