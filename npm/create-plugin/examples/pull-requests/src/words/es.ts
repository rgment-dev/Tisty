import type { Words } from "./index.ts";
import { timeIn } from "./time.ts";

export const es: Words = {
  never: "Todavía no se ha consultado GitHub.",
  checking: "Consultando GitHub…",
  found: (pulls, time) =>
    `${pulls === 1 ? "1 pull request abierto tiene" : `${pulls} pull requests abiertos tienen`} la etiqueta. Última comprobación: ${time}.`,
  time: timeIn("es"),
  checkNow: "Comprobar ahora",
  openSettings: "Abrir ajustes",
  trouble: {
    settings: () =>
      "Agrega el repositorio, como dueño/nombre, la etiqueta y el token en los ajustes.",
    token: () =>
      "GitHub no aceptó el token. Puede que haya caducado: guarda uno nuevo en los ajustes.",
    missing: () =>
      "GitHub no encuentra ese repositorio, o el token no puede leerlo. Revisa ambos en los ajustes.",
    limit: (time) => `GitHub pidió esperar. Próxima comprobación: ${time}.`,
    offline: (time) =>
      `No se pudo conectar con GitHub. Revisa tu conexión. Próxima comprobación: ${time}.`,
    odd: (time) => `No se pudo completar la comprobación. La próxima: ${time}.`,
    denied: () => "Al complemento le falta un permiso. Permítelo en los ajustes.",
  },
};
