# SDK

El SDK es la carpeta `sdk/` de la plantilla. Contiene las funciones para comunicarse con Tisty, construir la interfaz y probar el plugin. No se modifica: se actualiza con `npm run update`.

## Archivos

| Archivo | Contenido |
| :-- | :-- |
| `bridge.ts` | Llamadas, comandos, eventos y errores |
| `draw.ts` | Creación y actualización de la interfaz |
| `live.ts` | Leer algo y enterarse de sus cambios |
| `draft.ts` | Conservar lo que la persona escribe hasta guardarlo |
| `keys.ts` | Teclado en Windows y macOS |
| `line.ts` | Orden y repetición de las tareas asíncronas |
| `look.css`, `look.ts` | Estilos y colores de Tisty |
| `words.css` | Aspecto de lo que devuelve `docs.draw` |
| `api.d.ts` | Tipos de la API y del manifiesto |
| `rules.json` | Permisos, límites, categorías y licencias |
| `simulated.mjs` | El Tisty simulado de las pruebas |
| `check.mjs` | La revisión de `npm run check` |

## bridge.ts

| Función | Descripción |
| :-- | :-- |
| `call(método, parámetros)` | Hace una llamada a Tisty. Devuelve la respuesta o lanza `Refused`. |
| `hello` | Promesa con los datos iniciales: los permisos autorizados, el idioma, los colores y qué parte del plugin se abrió. |
| `onCommands(funciones)` | Registra una función por cada comando del manifiesto. |
| `onAsked(método, función)` | Registra la respuesta a un aviso o una petición de Tisty. |
| `Refused` | Error de una llamada rechazada. `why` indica el motivo y `data`, los detalles. |
| `saidOf(error, textos)` | Devuelve el texto del error para la persona. `textos` permite reemplazarlo para algunos motivos. |
| `decline(motivo)` | Rechaza una petición de Tisty con `busy`, `full`, `too-big`, `unfit` o `absent`. |
| `unminded(promesa)` | Ignora el error de una llamada y lo deja en la consola. |

## live.ts

Desde la API 1.1.

| Función | Descripción |
| :-- | :-- |
| `watch(método, parámetros, función)` | Hace una llamada que solo lee y pasa su respuesta a `función`, ahora y cada vez que cambia. Devuelve la función que la detiene. |

```ts
const stop = await watch("tasks.list", {}, (value) => {
  if (value) show(value.items);
  else showError();
});
```

- Pide el permiso de la llamada con la que lee, y ningún otro.
- `función` recibe cada vez la respuesta entera, con todas las páginas de una lista.
- Recibe `null` cuando eso ya no se puede leer. Conserva lo que ya mostrabas y ofrece reintentar.
- Cerrar la página también la detiene.

## draft.ts

Desde la API 1.1.

`draftFor(lugar, { whenClosed })` devuelve el borrador de lo que la persona escribe para un documento, una entrada, una entrada que todavía no existe o el bloque abierto. Tisty lo conserva, así que cerrar la página no pierde nada. Requiere `docs.add` o `docs.write`. El bloque abierto, `draftFor({ block: "open" })`, requiere `blocks.write`.

| Función | Descripción |
| :-- | :-- |
| `draft.left()` | Devuelve el texto que quedó sin guardar la última vez, o `null`. |
| `draft.hold(texto, huella)` | Le da a Tisty todo lo escrito hasta ahora. `huella` identifica lo que había cuando la persona empezó, si había algo. |
| `draft.drop()` | Descarta el borrador. |
| `saveDraft(draft)` | Guarda el borrador. Devuelve `null` si no había nada que guardar. |

`whenClosed` indica qué hace Tisty con el borrador al cerrarse la página:

| Valor | Qué hace |
| :-- | :-- |
| `save` | Lo guarda si no choca con nada y, si choca, lo conserva. Es lo que hace si no indicas nada. |
| `keep` | Lo conserva sin preguntar. |
| `ask` | Lo conserva, y la ventana de un bloque pregunta a la persona antes de cerrarse. |

## draw.ts

| Función | Descripción |
| :-- | :-- |
| `made(etiqueta, propiedades, …hijos)` | Crea un elemento HTML. |
| `drawn(etiqueta, atributos, …hijos)` | Crea un elemento SVG. |
| `icon(…trazos)` | Crea un icono con el tamaño del texto que lo acompaña. |
| `searchField(propiedades)` | Crea un campo de búsqueda sin corrección automática. |
| `say(elemento, texto)` | Cambia el texto de un elemento. |
| `name(elemento, texto)` | Define el nombre accesible de un elemento sin texto. |
| `place(contenedor, elementos)` | Coloca los elementos en orden y conserva el foco. Omite los que son `null`. |
| `each(clave, crear)` | Dibuja una lista y conserva cada elemento por su clave. |
| `isPlacing()` | Indica si `place` está moviendo elementos. Úsalo para no guardar en un `blur` causado por ese movimiento. |

## keys.ts

| Función | Descripción |
| :-- | :-- |
| `onMac()` | Indica si el sistema es macOS. |
| `modKey(evento)` | Indica si está presionada `⌘` en macOS o `Ctrl` en Windows. |
| `letterOf(evento)` | Devuelve la letra de la tecla en cualquier distribución. |
| `isComposed(evento)` | Indica si la persona está componiendo un carácter. |

## line.ts

| Función | Descripción |
| :-- | :-- |
| `oneAtATime(función)` | Devuelve una versión que no se ejecuta en paralelo. Si se pide otra vez mientras corre, se repite una vez al terminar. |

## simulated.mjs

| Función | Descripción |
| :-- | :-- |
| `tisty(t, opciones)` | Abre el plugin compilado en un Tisty simulado. Las opciones son `answers`, `without`, `language` y `uses`. |
| `refuses(motivo, datos)` | Crea una respuesta que rechaza la llamada. |
| `eventually(condición, texto)` | Espera hasta 5 segundos a que se cumpla la condición. |

[Pruebas](pruebas.md) explica cómo usarlas.

## Comandos

| Comando | Descripción |
| :-- | :-- |
| `npm run build` | Compila el plugin en `package/`. |
| `npm test` | Ejecuta las pruebas sobre el plugin compilado. |
| `npm run types` | Revisa los tipos. |
| `npm run check` | Compila y revisa todo lo que exige el directorio. |
| `npm run update` | Descarga la última versión publicada del SDK. |

## Estructura del proyecto

| Carpeta de `src/` | Contenido | Puede usar |
| :-- | :-- | :-- |
| `handlers/` | Una función por cada comando o petición de Tisty | `api/`, `core/`, `words/`, `sdk/` |
| `ui/` | La interfaz, sin llamadas a Tisty | `core/`, `words/`, `sdk/draw.ts`, `sdk/keys.ts` |
| `api/` | Las llamadas a Tisty | `core/`, `sdk/` |
| `core/` | La lógica propia, sin interfaz ni llamadas | Librerías de cálculo |
| `words/` | Los textos de cada idioma | Nada |

`npm run check` comprueba esta estructura. Los archivos HTML y sus `.ts` unen todas las partes.
