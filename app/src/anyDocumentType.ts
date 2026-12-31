import { useEffect, useSyncExternalStore } from "react";
import { type DocumentTypes, documentTypes, type TypeRow } from "./api/documentTypes";
import { inTongue, t } from "./locales";
import { typeSaid } from "./plugins/kept/keeping";

// Whether any plugin declares a type: Settings draws no section for none, and its search offers none either.
let any = false;
const listeners = new Set<() => void>();

export const anyDocumentType = (): boolean => any;

export const typesTold = (told: DocumentTypes): DocumentTypes => {
  const now = (told?.types ?? []).length > 0;
  if (now !== any) {
    any = now;
    for (const one of listeners) one();
  }
  return told;
};

const heard = (changed: () => void) => {
  listeners.add(changed);
  return () => void listeners.delete(changed);
};

/** A plugin's own title for the type, in the spoken language first. */
export const titleOf = (row: TypeRow): string | null => inTongue(row.titles) ?? row.title;

const own = (kind: string) => (kind === "doc" ? t("refKindDoc") : typeSaid(kind));

/** What the person knows each type by. Two that go by one title are told apart by their mark. */
export async function namesOfTypes(kinds: readonly string[]): Promise<readonly string[]> {
  if (kinds.length === 0) return kinds;
  const rows = await documentTypes()
    .then((told) => told.types)
    .catch(() => []);
  const all = [...rows.map(titleOf), ...["doc", "diary", "ideas"].map(own)];
  return kinds.map((kind) => {
    const row = rows.find((one) => one.kind === kind);
    const title = row && titleOf(row);
    if (!title) return own(kind);
    return all.filter((one) => one === title).length > 1 ? `${title} (${kind})` : title;
  });
}

export const useAnyDocumentType = (): boolean => {
  useEffect(() => {
    void documentTypes()
      .then(typesTold)
      .catch(() => undefined);
  }, []);
  return useSyncExternalStore(heard, anyDocumentType, anyDocumentType);
};
