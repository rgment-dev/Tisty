export interface Settings {
  readonly owner: string;
  readonly name: string;
  readonly label: string;
  /** The list the tasks go in, or null for none. */
  readonly list: string | null;
}

const REPOSITORY = /^([\w-]+)\/([\w.-]+)$/;

const words = (said: unknown) => (typeof said === "string" ? said.trim() : "");

/** What the person chose, or null while something it cannot do without is missing. */
export function settingsIn(said: Readonly<Record<string, unknown>>): Settings | null {
  const [, owner, name] = REPOSITORY.exec(words(said.repository)) ?? [];
  const label = words(said.label);
  // Of the token, Tisty only tells whether there is one.
  if (!owner || !name || !label || said.token !== true) return null;
  return { owner, name, label, list: typeof said.list === "string" ? said.list : null };
}
