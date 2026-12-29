import { datesIn } from "./dates.ts";
import type { Words } from "./index.ts";

export const es: Words = {
  ...datesIn("es"),
  weekStart: 1,
  failed: "No se pudo hacer. Inténtalo otra vez.",
  last: "Mes anterior",
  next: "Mes siguiente",
  goToday: "Hoy",
  chooseEvents: "Ver un archivo de calendario",
  morning: "Avisarme cada mañana",
  turnedOff: "Apagaste este aviso en Ajustes, y solo ahí se vuelve a encender.",
  complete: (title) => `Completar ${title}`,
  today: (tasks) => (tasks === 1 ? "Tienes 1 tarea para hoy." : `Tienes ${tasks} tareas para hoy.`),
};
