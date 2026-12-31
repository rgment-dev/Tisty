# Qué puede agregar un plugin

Un plugin puede agregar una o varias funciones a Tisty. Cada una se declara en `contributes`, dentro de `manifest.json`, y requiere un permiso. La excepción es el tema, que se declara en `theme` y no requiere ninguno.

## Elige la función que necesitas

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Mostrar información en una página propia | [Vista](#vistas) | `ui.views` |
| Ejecutar una acción desde la paleta | [Comando](#comandos) | `ui.commands` |
| Agregar una opción al menú de un documento, una tarea, una carpeta o una lista | [Opción de menú](#opciones-de-menú) | `ui.bars` y `ui.commands` |
| Mostrar contenido interactivo dentro de un documento | [Bloque](#bloques) | `ui.blocks` |
| Mostrar un tipo de documento con una interfaz propia | [Hoja](#hojas) | `ui.sheets` y `docs.read`, limitados al tipo de documento del plugin |
| Recibir texto desde la captura rápida | [Modo de captura](#modos-de-captura) | `ui.capture` |
| Ofrecer bloques ya empezados | [Modelo](#modelos) | `ui.blocks` |
| Permitir que la persona configure el plugin | [Ajustes](#ajustes) | `settings.own` |
| Cambiar los colores de Tisty | Tema (`theme`) | Ninguno |

## Vistas

Una vista es una página con su propia entrada en la barra lateral. Junto al nombre puede mostrar un número, como la cantidad de tareas pendientes.

```json
"views": [{ "id": "open", "title": "Open tasks", "icon": "list", "entry": "view.html" }]
```

Un plugin puede tener hasta 5 vistas.

### Una vista al lado de un documento

La persona puede abrir la vista al lado del documento o la tarea que está viendo. Si el plugin tiene permiso para leerlo, recibe su identificador en `near`:

```ts
const { near } = await hello;
```

En ese `hello`, `beside` es `true`. Tisty pone el título y el botón para cerrarla, así que no dibujes otro.

Si la persona pasa a otro documento o tarea, la vista sigue ahí y recibe un aviso. `near` no llega cuando no hay nada abierto o cuando el plugin no puede leerlo:

```ts
onAsked("view.changed", ({ near }) => mostrar(near));
```

Para llevar a la persona desde el menú de un documento hasta tu vista, declara una [opción de menú](#opciones-de-menú) y ábrela desde su comando, con el permiso `ui.open`:

```ts
await call("ui.open", { kind: "view", id: "open", beside: true });
```

## Comandos

Un comando es una acción que la persona ejecuta desde la paleta. Puede crear una tarea, modificar un documento o mostrar un aviso. Mientras se ejecuta, puede abrir una sola vez una vista del plugin: espera `ui.open` con `await` antes de que el comando termine.

```json
"commands": [{ "id": "add-review", "title": "Add a task to review the open ones" }]
```

```ts
onCommands({ "add-review": addReview });
```

Si el comando falla, Tisty avisa a la persona. Un plugin puede tener hasta 30 comandos.

## Opciones de menú

Una opción de menú ejecuta uno de los comandos del plugin sobre el elemento seleccionado. El campo `where` indica en qué menú aparece: `doc`, `task`, `folder`, `list` o `view`.

```json
"commands": [{ "id": "count", "title": "Count its words" }],
"bars": [{ "id": "count", "title": "Count its words", "where": "doc", "command": "count" }]
```

La opción aparece solo si el plugin tiene permiso para leer ese elemento. Un plugin puede tener hasta 20.

## Bloques

Un bloque muestra contenido interactivo dentro de un documento. Su contenido se guarda como texto en el mismo documento, dentro de un bloque de código, y se puede leer en cualquier editor de Markdown:

````text
```mi-plugin:steps
[x] Comprar pintura
[ ] Pintar
```
````

```json
"blocks": [{
  "language": "mi-plugin:steps",
  "title": "Steps",
  "entry": "block.html",
  "window": "edit.html",
  "starter": "[ ] First step"
}]
```

- `entry` muestra el bloque en el documento, en modo de solo lectura.
- `window` abre una ventana para modificarlo. Para guardar los cambios, el plugin necesita `blocks.write`.
- `starter` es el contenido inicial de un bloque nuevo.

Un plugin puede tener hasta 10 bloques.

## Hojas

Una hoja reemplaza la vista normal de un documento por una página del plugin. Sirve para un tipo de documento propio, como una receta con sus ingredientes a un lado. El documento sigue siendo Markdown: sin el plugin, se abre como cualquier otro.

Primero declara el tipo en `documents`, en la raíz del manifiesto. Después, la hoja que lo muestra, en `contributes`:

```json
"documents": [{
  "kind": "mi-plugin/recipe",
  "title": "Recipe",
  "marker": { "field": "kind", "value": "mi-plugin/recipe" },
  "madeBy": "person",
  "write": { "mode": "free", "rewrite": "yes", "attach": true }
}]
```

```json
"sheets": [{ "kind": "mi-plugin/recipe", "entry": "sheet.html" }]
```

El permiso `ui.sheets` lleva ese mismo `kind`. Un documento es de ese tipo si su encabezado dice `kind: mi-plugin/recipe`. Un plugin puede tener hasta 5 hojas.

## Modos de captura

Un modo de captura agrega un destino a la captura rápida, el campo que se abre desde cualquier programa. Lo que la persona escribe en ese modo lo recibe el plugin, y no se crea una tarea.

```json
"captures": [{ "id": "quote", "title": "Quote", "icon": "book", "hint": "Write a quote", "to": "Quotes", "most": 500 }]
```

```ts
onAsked("capture.keep", async ({ text }) => {
  await saveQuote(text);
});
```

Un plugin puede tener hasta 5 modos.

## Modelos

Un modelo es el contenido inicial de un bloque del plugin, guardado en un archivo dentro de `starts/`. La persona lo elige al crear un documento o al insertar un bloque, y no empieza desde cero.

```json
"create": [{
  "id": "steps",
  "title": "New steps",
  "language": "mi-plugin:steps",
  "starts": [{ "id": "move", "title": "Moving house", "source": "starts/move.txt" }]
}]
```

## Ajustes

Los ajustes aparecen en **Configuración › Complementos**. Pueden ser un interruptor, una lista de opciones, un texto, un número, una carpeta, una lista de tareas o una clave.

Para que la persona elija una carpeta de Tisty, usa un ajuste de tipo `folder`. `settings.get` te da su id, o `null` hasta que elija una, y no necesitas pedir permiso para leer sus documentos. Una carpeta del equipo se elige con `places.ask`.

Las claves se guardan en el sistema y el plugin no puede leerlas. Cuando necesita usar una, Tisty la envía directamente al sitio declarado en el manifiesto.

## Carpeta de agentes

Un plugin también puede mostrar tarjetas (`cards`) y filas en la barra lateral (`trees`) para la carpeta **Agentes**, que guarda lo que la persona prepara para sus agentes de IA: las reglas, que son instrucciones que siempre siguen; las skills, que son guías para una tarea concreta, y los hooks, que son scripts que se ejecutan solos en ciertos momentos. También puede mostrar una página propia al abrir la carpeta. Se usan solo si la persona elige ese plugin para mostrar la carpeta.

## Ejemplos

El código de los plugins oficiales es público:

| Plugin | Qué agrega |
| :-- | :-- |
| [Agentes](https://github.com/rgment-dev/tisty-plugin-agents) | Comandos, y las tarjetas y filas de la carpeta **Agentes** |
| [Brainsty](https://github.com/rgment-dev/tisty-plugin-brainsty) | Una vista |
| [Diagramas](https://github.com/rgment-dev/tisty-plugin-diagrams) | Un bloque, con su ventana de edición, y modelos |
| [Diario](https://github.com/rgment-dev/tisty-plugin-diary) | Una hoja y un modo de captura |
| [Ideas](https://github.com/rgment-dev/tisty-plugin-ideas) | Una hoja y un modo de captura |
