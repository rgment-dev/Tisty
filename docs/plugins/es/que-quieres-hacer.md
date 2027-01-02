# Qué quieres hacer

Busca aquí lo que quieres que haga tu plugin. Cada tabla indica qué llamada usar y qué permiso pide. Para elegir dónde lo ve la persona, lee [Qué puede agregar un plugin](que-puede-agregar.md).

Cada llamada tiene su ficha, con sus parámetros y un ejemplo, en la [referencia de la API](api.md).

## Trabajar con tareas

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Mostrar o buscar tareas | `tasks.list`, `tasks.search` | `tasks.read` |
| Leer una tarea con sus pasos y su página | `tasks.get` | `tasks.read`, y `docs.read` para la página |
| Leer sus notas y sus registros | `tasks.listNotes`, `tasks.listRecords` | `tasks.read` y `tasks.journal` |
| Crear una tarea | `tasks.create` | `tasks.write` |
| Agregar una nota a una tarea | `tasks.addNote` | `tasks.write` |
| Cambiar el título, la lista, las fechas, las etiquetas o los pasos | `tasks.update` | `tasks.change` |
| Completar una tarea o volver a abrirla | `tasks.close` | `tasks.close` |

`tasks.write` solo crea tareas y agrega notas. Para cambiar o completar una tarea, pide `tasks.change` o `tasks.close`. Ninguna llamada borra tareas.

## Trabajar con documentos

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Mostrar o buscar documentos | `docs.list`, `docs.search` | `docs.read` |
| Leer el texto de un documento | `docs.get` | `docs.read` |
| Mostrar las entradas de un documento con el aspecto de Tisty | `docs.draw` | `docs.read` |
| Crear un documento | `docs.create` | `docs.add` o `docs.write` |
| Agregar texto al final | `docs.append` | `docs.add` o `docs.write` |
| Reemplazar el texto completo | `docs.update` | `docs.write` |
| Proponer un cambio que la persona acepta o rechaza | `reviews.propose`, `reviews.outcome` | `reviews.propose` |
| Mover, ordenar o archivar documentos | `docs.move` | `docs.organize` |
| Cambiar los campos o las etiquetas | `docs.setFields` | `docs.organize` |
| Crear una carpeta | `docs.createFolder` | `docs.organize` |
| No perder lo que la persona está escribiendo | `drafts.hold`, `drafts.save` | `docs.write` |
| Saber cómo se enlazan las tareas y los documentos | `links.getNetwork`, `links.getCard` | `links.read`, y `tasks.read` o `docs.read` |

Para leer un documento reservado, como el diario, usa `docs.private` en lugar de `docs.read`.

## Guardar versiones y volver a ellas

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Guardar una versión, con nombre o sin él | `history.keep` | `history.keep` |
| Mostrar las versiones anteriores | `history.list`, `history.get` | `history.read` |
| Comparar dos versiones | `history.compare` | `history.read` |
| Volver a una versión | `history.restore` | `history.restore` |

Sirven para un documento y para un archivo de una carpeta que la persona eligió. Al volver a una versión, la persona ve las diferencias y decide.

## Conectarse a otros servicios

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Consultar o enviar datos a un sitio | `network.fetch` | `network.fetch` |
| Conectarse a una dirección que escribe la persona | `network.askSite` y `network.fetch` | `network.site`, o `network.local` si está en su equipo o en su red |
| Usar la cuenta de la persona en un servicio | `network.signIn` y `network.fetch` | `network.signIn` |
| Usar una clave sin que el plugin la lea | Un [ajuste](que-puede-agregar.md#ajustes) de tipo `secret` | `settings.own` y `network.fetch` |
| Compartir un documento por tu servicio | `share.create`, `share.check`, `share.renew` y `share.delete` | `share.provider` y `network.fetch` |

Las llamadas `share.*` las hace Tisty cuando la persona comparte: el plugin [las recibe con `onAsked`](comunicacion.md#responder-a-un-evento) y las responde. Los sitios de `network.fetch` y los [servicios](manifiesto.md#accounts) de `network.signIn` se escriben en el manifiesto. El ejemplo `pull-requests`, en [Crea tu primer plugin](primer-plugin.md#prueba-otro-ejemplo), usa una clave y trabaja en segundo plano.

## Trabajar con archivos

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Guardar un archivo donde la persona elija | `ui.save` | `ui.save` |
| Pedir una carpeta a la persona | `places.ask` | El de lo que harás en ella: `files.read`, `mirror.in` o `mirror.out` |
| Leer los archivos de esa carpeta | `files.list`, `files.read` | `files.read` |
| Saber que algo cambió en ella | `places.changed` | `files.hear` y `files.read` |
| Leer una sola vez los archivos que elija la persona | `places.ask` con `once`, y `files.read` | `files.pick` |
| Mostrar los archivos adjuntos de un documento o una tarea | `files.list`, `files.read` | `files.attached`, y `files.attached-content` para leer su contenido |
| Guardar un archivo dentro de Tisty | `files.add` | `files.add` |

`places.ask` abre una ventana donde la persona elige. El plugin recibe un nombre para usar en las demás llamadas, no la ruta.

## Mantener archivos y documentos iguales

Un espejo (`mirror.set`) une documentos con archivos de una carpeta elegida con `places.ask`. Tisty pregunta una vez y después pasa los cambios de un lado al otro.

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Traer a Tisty un archivo o una carpeta | `mirror.set` con `way: "in"` | `mirror.in` |
| Escribir en archivos un documento o una carpeta de Tisty | `mirror.set` con `way: "out"` | `mirror.out` |
| Pasar los cambios en los dos sentidos | `mirror.set` con `way: "both"` | `mirror.in` y `mirror.out` |
| Mostrar cómo está cada archivo | `mirror.list` | El del espejo |
| Pausar el espejo o terminarlo | `mirror.pause`, `mirror.drop` | El del espejo |

Si los dos lados cambian lo mismo, decide la persona. Si otro programa obedece o ejecuta esos archivos, pide `mirror.obeyed` o `mirror.runnable` en lugar de `mirror.out`.

## Ejecutar programas y usar el equipo

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Ejecutar un script una vez | `processes.run` | `processes.run` |
| Aprobar un script para que lo ejecute otro programa | `processes.keep` | `processes.keep` |
| Saber si un programa está instalado | `device.findPrograms` | `device.programs` |
| Grabar sonido o tomar una foto | `device.record` | `device.record` |

La persona lee cada script antes de aprobarlo.

## Mantenerse al día y avisar

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Saber que algo cambió | `events.changed` | `events.hear` |
| Recibir una lista otra vez cuando cambia | `live.watch`, `live.changed` | El de la llamada que se sigue, como `tasks.read` |
| Hacer algo a una hora | `clock.set`, `clock.rang` | `clock.own` |
| Conservar datos del plugin en este equipo | `store.set`, `store.get` | `store.own` |
| Llevar esos datos a los otros equipos de la persona | `store.set` con `synced` | `store.synced` |
| Leer los ajustes que eligió la persona | `settings.get` | `settings.own` |
| Mostrar un aviso del sistema | `notices.show` | `notices.show` |
| Abrir una tarea o un documento | `ui.open` | `ui.open` |
| Copiar algo al portapapeles | `ui.copy` | `ui.copy` |

`events.changed`, `places.changed`, `live.changed` y `clock.rang` las hace Tisty, y el plugin las recibe con `onAsked`.

## Si no lo encuentras

Estas tablas reúnen lo más común, no todo lo que se puede hacer. Revisa la [referencia completa](api.md). Si falta algo que tu plugin necesita, [cuéntanos qué quieres lograr](https://github.com/rgment-dev/Tisty/issues/new/choose).
