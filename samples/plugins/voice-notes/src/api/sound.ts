import { call } from "../../sdk/bridge.ts";

const ENDINGS = ["mp3", "m4a", "ogg", "opus", "wav", "webm"];

/** Keeps in Tisty the recording the person chooses, and gives the Markdown that plays it. Null when they choose none. */
export async function chooseSound(): Promise<string | null> {
  const asked = { kind: "files", uses: ["read"], once: true, endings: ENDINGS } as const;
  const [file] = (await call("places.ask", asked)).items;
  if (file === undefined) return null;
  return (await call("files.add", { name: file.title, from: { place: file.place } })).cite;
}
