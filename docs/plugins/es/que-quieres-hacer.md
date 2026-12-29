# Qué quieres hacer

Busca aquí lo que quieres que haga tu plugin. Cada tabla indica qué llamada usar y qué permiso pide, y puedes combinarlas como quieras. Para elegir dónde lo ve la persona, lee [Qué puede agregar un plugin](que-puede-agregar.md).

Cada llamada tiene su ficha, con sus parámetros y un ejemplo, en la [referencia de la API](api.md).

## Trabajar con tareas

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Mostrar o buscar tareas | `tasks.list`, `tasks.search` | `tasks.read` |
| Leer una tarea con sus pasos y su página | `tasks.get` | `tasks.read`, y `docs.read` para la página |
| Leer sus notas y sus registros | `tasks.listNotes`, `tasks.listRecords` | `tasks.read` y `tasks.journal` |
| Crear una tarea | `tasks.create` | `tasks.write` |
| Agregar una nota a una tarea | `tasks.addNote` | `tasks.write` |

`tasks.write` crea tareas y agrega notas. No permite cambiar, completar ni borrar las que ya existen.

## Trabajar con documentos

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Mostrar o buscar documentos | `docs.list`, `docs.search` | `docs.read` |
| Leer el texto de un documento | `docs.get` | `docs.read` |
| Mostrar las entradas de un documento con el aspecto de Tisty | `docs.draw` | `docs.read` |
| Crear un documento | `docs.create` | `docs.write` |
| Agregar texto al final | `docs.append` | `docs.write` |
| Reemplazar el texto completo | `docs.update` | `docs.write` |
| Saber cómo se enlazan las tareas y los documentos | `links.getNetwork`, `links.getCard` | `links.read`, y `tasks.read` o `docs.read` |

Para leer un documento reservado, como el diario, usa `docs.private` en lugar de `docs.read`.

## Conectarse a otros servicios

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Consultar o enviar datos a un sitio | `network.fetch` | `network.fetch` |
| Usar una clave sin que el plugin la lea | Un [ajuste](que-puede-agregar.md#ajustes) de tipo `secret` | `settings.own` y `network.fetch` |
| Compartir un documento por tu servicio | `share.create`, `share.check`, `share.renew` y `share.delete` | `share.provider` y `network.fetch` |

Las llamadas `share.*` las hace Tisty cuando la persona comparte: el plugin [las recibe con `onAsked`](comunicacion.md#responder-a-un-evento) y las responde. Los sitios se escriben en el manifiesto. El ejemplo `pull-requests`, en [Crea tu primer plugin](primer-plugin.md#prueba-otro-ejemplo), usa una clave y trabaja en segundo plano.

## Trabajar con archivos y programas

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Guardar un archivo donde la persona elija | `ui.save` | `ui.save` |
| Leer archivos que la persona aprobó | `linked.ask`, `linked.list` y `linked.get` | `linked.read` |
| Escribir documentos en archivos fuera de Tisty | `linked.ask` y `linked.propose` | `linked.write` y `docs.read` |
| Ejecutar un script | `processes.run` | `processes.run` |

Las rutas que puede pedir el plugin se escriben en `linked`, dentro del [manifiesto](manifiesto.md). La persona aprueba cada cambio en un archivo y cada script.

## Mantenerse al día y avisar

| Para… | Usa | Permiso |
| :-- | :-- | :-- |
| Saber que algo cambió | `events.changed` | `events.hear` |
| Conservar datos del plugin en este equipo | `store.set`, `store.get` | `store.own` |
| Leer los ajustes que eligió la persona | `settings.get` | `settings.own` |
| Mostrar un aviso del sistema | `notices.show` | `notices.show` |
| Abrir una tarea o un documento | `ui.open` | `ui.open` |
| Copiar algo al portapapeles | `ui.copy` | `ui.copy` |

`events.changed` también la hace Tisty, y el plugin la recibe con `onAsked`.

## Si no lo encuentras

Estas tablas reúnen lo más común, no todo lo que se puede hacer. Revisa la [referencia completa](api.md). Si falta algo que tu plugin necesita, [cuéntanos qué quieres lograr](https://github.com/rgment-dev/Tisty/issues/new/choose).
