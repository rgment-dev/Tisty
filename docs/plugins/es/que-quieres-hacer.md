# Qué quieres hacer

Busca aquí lo que quieres que haga tu plugin. Cada tabla indica qué llamada usar y qué permiso pide, y puedes combinarlas como quieras. Para elegir dónde lo ve la persona, lee [Qué puede agregar un plugin](que-puede-agregar.md).

Cada llamada tiene su ficha, con sus parámetros y un ejemplo, en la [referencia de la API](api.md).

Varias de estas llamadas son de la API 1.1 y necesitan Tisty 1.62. La [referencia](api.md) dice desde qué versión existe cada una, y [Mantener el plugin al día](actualizar.md#pasar-de-la-api-10-a-la-11), cómo pasar un plugin de la 1.0.

## Trabajar con tareas

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Mostrar o buscar tareas | `tasks.list`, `tasks.search` | `tasks.read` |
| Leer una tarea con sus pasos y su página | `tasks.get` | `tasks.read`, y `docs.read` para la página |
| Leer sus notas y sus registros | `tasks.listNotes`, `tasks.listRecords` | `tasks.read` y `tasks.journal` |
| Crear una tarea o agregarle una nota | `tasks.create`, `tasks.addNote` | `tasks.write`, y `notices.show` para un recordatorio |
| Cambiar su título, lista, días, etiquetas o pasos | `tasks.update` | `tasks.change` |
| Completarla o volver a abrirla | `tasks.close` | `tasks.close` |

Son tres permisos aparte: `tasks.write` no cambia ni completa las tareas que ya existen. Pide solo el que uses.

Con `every`, `tasks.list` y `tasks.search` filtran por lista, etiquetas, prioridad y fechas.

## Trabajar con documentos

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Mostrar o buscar documentos | `docs.list`, `docs.search` | `docs.read` |
| Leer el texto de un documento | `docs.get` | `docs.read` |
| Mostrar las entradas de un documento con el aspecto de Tisty | `docs.listEntries` y `docs.draw` | `docs.read` |
| Mostrar cualquier texto en Markdown como se vería en un documento | `texts.draw` | Ninguno |
| Crear un documento o agregar texto al final | `docs.create`, `docs.append` | `docs.add` |
| Agregar una entrada, bajo un día o un encabezado | `docs.addEntry`, con `kind` para un tipo o `doc` para un documento | `docs.add` |
| Cambiar una entrada o moverla | `docs.updateEntry`, `docs.moveEntry` | `docs.write` |
| Quitar entradas y poder deshacerlo, o preguntar antes a la persona | `docs.removeEntries`, `docs.deleteEntry` | `docs.write` |
| Reemplazar el texto completo | `docs.update` | `docs.write` |
| Conservar lo que la persona escribe hasta que lo guarde | `draftFor`, de `sdk/draft.ts` | `docs.add` o `docs.write` |
| Cambiar sus campos y etiquetas, moverlo o crear una carpeta | `docs.setFields`, `docs.move`, `docs.createFolder` | `docs.organize` |
| Saber cómo se enlazan las tareas y los documentos | `links.getNetwork`, `links.getCard` | `links.read`, y `tasks.read` o `docs.read` |

`docs.write` incluye lo que permite `docs.add`. Para leer un documento reservado, como el diario, usa `docs.private` en lugar de `docs.read`.

## Volver atrás y proponer cambios

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Guardar una versión, con nombre o sin él | `history.keep` | `history.keep` |
| Mostrar y leer versiones anteriores | `history.list`, `history.get` | `history.read` |
| Comparar dos versiones, documentos o archivos | `history.compare` | El que permite leer cada uno |
| Volver a una versión | `history.restore` | `history.restore` |
| Proponer un cambio sin escribirlo | `reviews.propose` | `reviews.propose` |
| Saber cómo terminó lo que propuso el plugin | `reviews.outcome` | `reviews.propose` |
| Mostrar lo que espera a la persona | `reviews.list`, `reviews.open` | `reviews.read` |

La persona ve los cambios y decide. Lo que ya se decidió deja de aparecer en `reviews.list`. De lo que propuso, el plugin puede saber si se aceptó o no, nunca qué vio o escribió la persona.

`history.*` también sirve para un archivo de un lugar: Tisty guarda una versión cada vez que escribe encima.

## Trabajar con archivos y carpetas

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Leer una vez el archivo que la persona elija | `places.ask` con `once`, y `files.read` | `files.pick` |
| Leer una carpeta que la persona elija | `places.ask`, `files.list` y `files.read` | `files.read` |
| Saber que algo cambió en esa carpeta | Responder `places.changed` | `files.hear` y `files.read` |
| Guardar un archivo dentro de Tisty | `files.add` | `files.add` |
| Guardar un archivo donde la persona elija | `ui.save` | `ui.save` |
| Quitar una línea de la configuración de otro programa y poder devolverla | `files.setAside`, `files.listAside` y `files.putBack` | `mirror.obeyed` o `mirror.runnable` |
| Traer archivos a Tisty y mantenerlos al día | `mirror.set` con `way: "in"` | `mirror.in` |
| Escribir documentos en una carpeta y mantenerlos al día | `mirror.set` con `way: "out"` | `mirror.out` |
| Traer un formato que Tisty no conoce | `mirror.set` con `shaped`, y responder `mirror.shape` | `mirror.in` |
| Grabar sonido o sacar una foto | `device.record` | `device.record` |

`files.read` entrega el archivo en la forma que pidas: texto, Markdown, tabla o eventos de calendario. La persona elige cada carpeta, y el plugin nunca sabe dónde está. `places.changed` avisa de que algo cambió, no de qué: vuelve a leer la carpeta.

`ui.save` guarda texto, o cualquier otro archivo en base64 con `bytes`: imágenes o `.zip`, entre otros. Tisty rechaza los que podrían ejecutar algo. Para un libro de Excel, envía las hojas y las celdas en `table`, y Tisty escribe el `.xlsx`.

Con `device.record`, Tisty abre su propia ventana y la persona graba, detiene y acepta. El plugin recibe el archivo solo si la persona lo acepta, y nada lo usa hasta que lo pongas en un documento o en una tarea.

Un espejo (`mirror.*`) vigila los dos lados por ti: no hace falta leer la carpeta cada cierto tiempo ni comparar archivos. Va en un sentido o en ambos, y no exige historial ni ningún otro permiso, salvo que elijas los documentos por su tipo, sus etiquetas o sus campos, que necesita `docs.read`.

El nombre de un archivo puede decir lo que hay en un documento. Por eso `mirror.list` solo se lo da a un plugin con `docs.read`: pídelo como opcional y, sin él, muestra cuántos documentos hay. En cada tarjeta, el `to` de sus `ends` trae entonces `place` y no `file`.

Lo que entra como documento puede tener hasta 500 KB. Un archivo más largo queda en espera, así que al responder `mirror.shape` deja fuera lo que la persona no necesita leer.

### Traer una carpeta a Tisty

Este espejo convierte en documento cada archivo con texto de una carpeta, y trae después lo que cambie en él. Solo necesita `mirror.in`:

```ts
await call("mirror.set", {
  mirrors: [{ mirror: "texts", from: { things: [{ place }] }, way: "in" }],
});
```

`place` es lo que te dio `places.ask` con `uses: ["in"]`. Como no hay `to`, la persona elige en la misma pregunta la carpeta de Tisty donde van los documentos, y el plugin no sabe cuál es. Para traer solo una parte, agrega `file` junto a `place`: una carpeta de ese lugar o un archivo.

- Nunca escribe en la carpeta de origen. Si se borra un archivo, su documento se queda.
- Markdown y texto llegan tal cual. Otro archivo con texto, como una tabla o un script, llega como un bloque de código.
- Trae hasta 2.000 archivos por carpeta. Las contraseñas y claves que Tisty reconoce llegan tapadas.
- Si la persona cambió el documento en Tisty y también cambia el archivo, Tisty no escribe encima: espera.
- En `mirror.list`, un archivo que aún no es documento tiene `of: null`.

### Editar tus documentos en otra aplicación

Este espejo mantiene cada documento de una carpeta de Tisty como un archivo, y trae lo que cambie en ese archivo:

```ts
await call("mirror.set", {
  mirrors: [
    {
      mirror: "notes",
      from: { every: { folder } },
      to: [{ place, path: "{title}.md" }],
      way: "both",
    },
  ],
});
```

`folder` es el id de la carpeta de Tisty: el valor que da `settings.get` en un [ajuste](que-puede-agregar.md#ajustes) de tipo `folder`. `place` es lo que te dio `places.ask` con `uses: ["in", "out"]`. El nombre en `mirror` es tuyo: si vuelves a llamar con el mismo, cambias ese espejo.

- Sigue a los documentos que ya están en Tisty y a los que lleguen a esa carpeta. Un archivo sin documento no entra: para eso está [Traer una carpeta a Tisty](#traer-una-carpeta-a-tisty).
- Si el archivo ya estaba y dice otra cosa, o cambiaron los dos lados, Tisty espera a que la persona elija.
- `mirror.list` da una tarjeta por cada documento. Un espejo sin nada da una sola tarjeta, con `of: null` y sin `ends`. Si no tienes ninguno, la lista está vacía.
- Muestra `said` tal como llega: dice cómo está cada uno, en el idioma de la persona. Ofrece solo lo que permite `may`.
- Si `may` incluye `place`, llama a `places.ask` con ese `place`, el mismo `kind` y los mismos `uses`, y sin `suggest`, y la persona lo elige otra vez.
- `mirror.pause` pausa el espejo en este equipo, o lo retoma con `paused: false`. Cada tarjeta dice en `paused` quién lo pausó: ofrece retomarlo solo si fue el plugin. Lo que pausó la persona, solo ella lo retoma.
- Si la persona quita el permiso de un sentido, el otro sigue. En `ends`, `stopped` dice cuál se detuvo.

## Conversar con un agente

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Abrir una conversación, también sobre un documento o una tarea | `talks.open`, con `of` | `talks.open` |
| Mostrar lo que se dice | `watch("talks.get", …)` | `talks.open` |
| Escribir en el campo de la persona, que decide si lo envía | `talks.fill` | `talks.open` |
| Enviar un mensaje sin que la persona lo revise | `talks.send` | `talks.send` |
| Guardar la conversación en un documento que la sigue | `mirror.set` con `way: "in"` | `mirror.in` |
| Guardar solo una respuesta | `docs.create` | `docs.add` |

Con `of`, el plugin solo dice de qué documento o tarea se trata. Lo que el agente recibe lo prepara Tisty. Si no dices qué agente, la persona elige uno de los suyos.

`talks.*` se activa aparte del resto de la API 1.1. En un Tisty que no la tenga, no se puede instalar un plugin que pida `talks.open`.

Solo un plugin revisado por Tisty puede conversar con un agente. Para probar el tuyo mientras lo creas, actívalo en **Ajustes**.

Si el plugin también envía datos fuera de Tisty, necesita además `sends.confirmed`: la persona ve y autoriza cada envío.

## Conectarse a otros servicios

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Consultar o enviar datos a un sitio del manifiesto | `network.fetch` | `network.fetch` |
| Conectarse a una dirección que escriba la persona | `network.askSite` y `network.fetch` | `network.site`, o `network.local` en su equipo o su red |
| Entrar en la cuenta de la persona | `network.signIn` | `network.signIn` |
| Usar una clave sin que el plugin la lea | Un [ajuste](que-puede-agregar.md#ajustes) de tipo `secret` | `settings.own` y `network.fetch` |
| Compartir un documento por tu servicio | `share.create`, `share.check`, `share.renew` y `share.delete` | `share.provider` y `network.fetch` |

`network.fetch` espera 8 segundos y entrega texto. Para lo demás:

- Envía una imagen u otro archivo con `bytes`, en base64, en vez de `body`. Con `file` envías uno de un lugar o guardado en Tisty, y con `parts`, un formulario con archivos.
- Recíbelo con `form`, y viene en `content`: `"bytes"` para un archivo, `"text"` o `"markdown"` para un texto largo, `"events"` para un calendario y `"data"` para JSON, TOML o XML.
- Si `next` no es `null`, falta una parte: pídela con `after`, junto a la misma `url` y, si la usaste, la misma cuenta o clave. Tisty guarda la respuesta cinco minutos y no la pide de nuevo al sitio.
- Si el sitio tarda, usa `waitSeconds`, hasta 600.

Las llamadas `share.*` las hace Tisty cuando la persona comparte: el plugin [las recibe con `onAsked`](comunicacion.md#responder-a-un-evento) y las responde.

## Mantenerse al día y avisar

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Mostrar algo y que se actualice solo | `watch`, de `sdk/live.ts` | El de la llamada que lee |
| Activarse a una hora o cada cierto tiempo | `clock.set`, `clock.list`, y responder `clock.rang` | `clock.own` |
| Mostrar un aviso del sistema | `notices.show` | `notices.show` |
| Saber cuánto se usó o cambió algo | `activity.get` | `activity.read` |
| Conservar datos del plugin en este equipo | `store.set`, `store.get` | `store.own` |
| Llevarlos a los otros equipos de la persona | `store.set` con `sync: true` | `store.synced` |
| Guardarlos en una tarea, un documento o una carpeta, y leerlos todos a la vez | `store.set` con `of`, y `store.getAll` | `store.own` o `store.synced` |
| Leer los ajustes que eligió la persona | `settings.get` | `settings.own` |
| Abrir una tarea o un documento | `ui.open` | `ui.open` |
| Copiar algo al portapapeles | `ui.copy` | `ui.copy` |

`activity.get` responde, día por día, cuántas veces cambió cada documento, tarea o script del plugin, y cuántas se leyó o se ejecutó. También dice quién lo hizo. Lo que Tisty no sabe llega como `null`, nunca como cero. Las lecturas y ejecuciones se guardan 30 días, y son solo las de este equipo.

## Ejecutar un script

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Ejecutarlo una vez, con datos de entrada, salida y una carpeta donde trabajar | `processes.run` con `input`, `output` y `place` | `processes.run` |
| Aprobarlo para que otro programa lo ejecute | `processes.keep` | `processes.keep` |
| Ver los aprobados o retirar uno | `processes.list`, `processes.drop` | `processes.keep` |

La persona lee el script completo antes de aceptar.

## Si no lo encuentras

Estas tablas reúnen lo más común, no todo lo que se puede hacer. En [Ideas para empezar](ideas.md) hay ejemplos de cómo se combinan. Revisa la [referencia completa](api.md). Si falta algo que tu plugin necesita, [cuéntanos qué quieres lograr](https://github.com/rgment-dev/Tisty/issues/new/choose).
