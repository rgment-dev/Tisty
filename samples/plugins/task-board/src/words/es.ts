import type { Words } from "./index.ts";

export const es: Words = {
  loading: "Cargando…",
  failed: "No se pudo hacer. Inténtalo otra vez.",
  noList: "Sin lista",
  done: "Hechas hoy",
  column: (name, tasks) => `${name} (${tasks})`,
  moveTo: (title) => `Columna de ${title}`,
};
