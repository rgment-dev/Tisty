import { docAimed } from "../markdown";

type Aim = NonNullable<ReturnType<typeof docAimed>>;

const aims = new Map<string, Aim>();
const tickets = new Map<string, string>();

/** What a page is given in place of the document a link leads to: the same each time, so a drawing stays as it was. */
export const glanceTicket = (to: string): string | null => {
  const aimed = docAimed(to);
  if (!aimed?.file) return null;
  const had = tickets.get(to);
  if (had) return had;
  const ticket = crypto.randomUUID();
  tickets.set(to, ticket);
  aims.set(ticket, aimed);
  return ticket;
};

export const aimOf = (ticket: string): Aim | undefined => aims.get(ticket);
