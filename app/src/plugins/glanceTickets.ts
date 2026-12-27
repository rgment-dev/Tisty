import { docAimed } from "../markdown";

type Aim = NonNullable<ReturnType<typeof docAimed>>;

interface Given {
  readonly aims: Map<string, Aim>;
  readonly tickets: Map<string, string>;
}

const given = new Map<string, Given>();

/** What a page of that plugin is given in place of the document a link leads to: the same each time, so a drawing stays as it was. */
export const glanceTicket = (plugin: string, to: string): string | null => {
  const aimed = docAimed(to);
  if (!aimed?.file) return null;
  const { aims, tickets } = given.get(plugin) ?? { aims: new Map(), tickets: new Map() };
  given.set(plugin, { aims, tickets });
  const ticket = tickets.get(to) ?? crypto.randomUUID();
  tickets.set(to, ticket);
  aims.set(ticket, aimed);
  return ticket;
};

export const aimOf = (plugin: string, ticket: string): Aim | undefined =>
  given.get(plugin)?.aims.get(ticket);

/** The tickets of a plugin go with it: only those still open keep theirs. */
export const ticketsKept = (open: ReadonlySet<string>) => {
  for (const plugin of given.keys()) if (!open.has(plugin)) given.delete(plugin);
};
