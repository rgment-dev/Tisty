import type { Words } from "./index.ts";

export const es: Words = {
  loading: "Cargando…",
  failed: "No se pudo hacer. Inténtalo de nuevo.",
  none: "Elige una carpeta y cada texto que haya en ella será un documento.",
  choose: "Elegir la carpeta",
  here: "Decir dónde está en este equipo",
  bring: "Traerlos también en este equipo",
  stop: "Detener",
  came: (count) => (count === 1 ? "Llegó un documento." : `Llegaron ${count} documentos.`),
};
