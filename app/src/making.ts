import { docNewDiagram } from "./api/documents";
import type { PluginStarted } from "./api/plugins";
import { docNew, docWrite } from "./core";
import { docCard } from "./markdown";
import { type Creating, startedAs } from "./plugins/calls/documents/creating";

export interface Born {
  id: string;
  said: string;
}

export const spawned = (name: string, folder?: string, pageOf?: string): Promise<Born> => {
  const said = name.trim();
  if (!said) return Promise.reject(new Error("untitled"));
  return docNew(folder, pageOf)
    .then((made) => docWrite(made.id, `# ${said}\n\n`).then(() => made))
    .then((made) => ({ id: made.id, said: docCard(made.id, said) }));
};

export interface Drafted {
  readonly id: string;
  readonly title: string;
  readonly folder?: string;
  // In bytes, as the core counts, since the diagram window finds its block by it.
  readonly at: number;
  readonly source: string;
}

const written = async (
  said: string,
  folder: string | undefined,
  { source, fence, header }: PluginStarted,
) => {
  const head = `${header ?? ""}# ${said}\n\n`;
  const made = await docNewDiagram(folder);
  // Written over nothing known, the words of a whole document do not count as typed by the person.
  const isWhole = header !== undefined;
  await docWrite(made.id, `${head}${fence}\n`, isWhole || undefined);
  return { id: made.id, title: said, folder, at: new TextEncoder().encode(head).length, source };
};

export const draftedBy = async (
  name: string,
  create: Creating,
  start: string,
  into?: string,
): Promise<Drafted> => {
  const said = name.trim();
  if (!said) throw new Error("untitled");
  return written(said, into, await startedAs(create, start));
};
