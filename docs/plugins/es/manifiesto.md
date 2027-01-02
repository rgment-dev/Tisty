# Manifiesto

`manifest.json` describe el plugin: quién lo hace, qué agrega a Tisty y qué permisos pide. Tisty lo lee sin ejecutar el código del plugin y rechaza el manifiesto si tiene un campo que no conoce.

## Ejemplo

```json
{
  "id": "mi-plugin",
  "name": "My plugin",
  "version": "1.0.0",
  "api": "1.1.0",
  "tisty": ">=1.62.0",
  "description": "Lists the open tasks.",
  "categories": ["planning"],
  "author": { "name": "Ana", "url": "https://github.com/ana" },
  "repository": "https://github.com/ana/mi-plugin",
  "license": "MIT",
  "platforms": ["windows", "macos"],
  "permissions": [
    { "id": "tasks.read", "required": true, "why": "Show your open tasks." },
    { "id": "ui.views", "required": true, "why": "Add the view of your open tasks." }
  ],
  "contributes": {
    "views": [{ "id": "open", "title": "Open tasks", "icon": "list", "entry": "view.html" }]
  }
}
```

## Campos obligatorios

| Campo | Tipo | Descripción |
| :-- | :-- | :-- |
| `id` | `string` | Identificador único: de 3 a 40 letras minúsculas, números o guiones, con una letra al inicio. No se puede cambiar después de publicar. |
| `name` | `string` | Nombre del plugin. Máximo 60 caracteres. |
| `version` | `string` | Versión del plugin, como `1.0.0`. |
| `api` | `string` | Versión de la API para la que se escribió. |
| `tisty` | `string` | Primera versión de Tisty en la que funciona, como `>=1.62.0`. |
| `description` | `string` | Qué hace el plugin. Máximo 300 caracteres. |
| `author` | `object` | Nombre (`name`) y dirección (`url`) del autor. |
| `repository` | `string` | Dirección del repositorio en GitHub. |
| `license` | `string` | Una de las [licencias admitidas](librerias.md#licencias-admitidas). |
| `platforms` | `string[]` | Sistemas en los que funciona: `windows`, `macos` o `linux`. |
| `permissions` | `object[]` | [Permisos](permisos.md) que pide. |
| `contributes` | `object` | Lo que [agrega a Tisty](#contributes). |

## Campos opcionales

| Campo | Tipo | Descripción |
| :-- | :-- | :-- |
| `categories` | `string[]` | Una o dos [categorías](#categorías). El directorio las exige. |
| `keywords` | `string[]` | Palabras para la búsqueda. Máximo 8, de hasta 30 caracteres. |
| `about` | `string` | Descripción ampliada, en texto sin formato. Máximo 1000 caracteres. |
| `icon` | `string` | [Icono](#iconos) del plugin en Configuración. Sin él, el de su primera vista u opción de menú. |
| `awake` | `boolean` | Mantiene siempre activo `index`, el [código en segundo plano](como-funciona.md). |
| `bundles` | `object[]` | [Librerías](librerias.md) incluidas en el plugin. |
| `uses` | `string[]` | Librerías que presta Tisty. Hoy es `mermaid@13`, solo para un plugin que dibuja los bloques `mermaid`. |
| `linked` | `string[]` | Archivos que puede pedir un plugin con `linked.ask`, de la API 1.0. Desde la 1.1, usa [`places.ask`](api.md), que no necesita este campo. |
| `documents` | `object[]` | Tipos de documento propios del plugin. |
| `theme` | `object` | Colores para los modos claro (`light`) y oscuro (`dark`). |

## Categorías

| Valor | Nombre en Tisty |
| :-- | :-- |
| `developers` | Desarrollo |
| `writing` | Escritura |
| `planning` | Tareas y planificación |
| `visuals` | Diagramas y visualización |
| `agents` | Agentes e IA |
| `integrations` | Integraciones |
| `personal` | Personal |
| `appearance` | Apariencia |

## contributes

Cada elemento tiene un identificador (`id`) y un título (`title`), salvo que la tabla indique otra cosa. [Qué puede agregar un plugin](que-puede-agregar.md) explica cuándo usar cada uno.

### views

| Campo | Descripción |
| :-- | :-- |
| `icon` | [Icono](#iconos) de la entrada en la barra lateral. |
| `entry` | Archivo HTML de la vista. |
| `header` | Quién dibuja el encabezado: `tisty` (por defecto) u `own`, el plugin. |
| `ahead` | Hasta 3 llamadas de lectura que Tisty hace por adelantado mientras la vista se abre. |
| `opening` | Qué se ve mientras la vista se abre: `tisty` (por defecto), la espera de Tisty; `own`, lo que dibuja la vista; `until-asked`, la espera de Tisty hasta que la vista hace todas las llamadas de `ahead`. |

### commands

Solo tiene `id` y `title`. El código que lo ejecuta se registra con `onCommands`.

### bars

| Campo | Descripción |
| :-- | :-- |
| `where` | Menú en el que aparece: `doc`, `task`, `folder`, `list`, `view` o `block`. |
| `command` | Comando que ejecuta. |
| `icon` | [Icono](#iconos) de la opción. |
| `when` | Condición para mostrarla: tipos de documento (`kinds`), bloqueado (`locked`), archivado (`archived`) o, en `folder`, para qué carpeta de agentes es (`agents`) y si sincroniza (`syncs`). |
| `menu` | En `block`, indica que el botón abre un menú. |
| `reason` | Texto que explica por qué está desactivada. |

En `folder`, `agents` requiere el permiso `agents.read`: `"agents": "root"` muestra la opción solo en la carpeta **Agentes**, y `"agents": "assistant"`, solo en las carpetas de un agente de este equipo. `syncs` solo se puede usar junto a `agents`: con `true`, la opción aparece mientras la carpeta, o ese agente, sincroniza; con `false`, mientras está en pausa. Si toda la carpeta está en pausa, no aparece ninguna opción de un agente con `syncs`.

En `folder`, `{name}` en el título, una sola vez, se reemplaza por el nombre de la carpeta, o por el del agente con `"agents": "assistant"`. Lo escribe Tisty y tu complemento no lo recibe. El nombre de una carpeta requiere la API 1.1.

Con la API 1.1, `"folder": "chosen"` muestra una opción de `doc` o `folder` solo dentro de las carpetas que la persona le pide a tu complemento que muestre, y `"folder": "root"` muestra una opción de `folder` solo en las carpetas que no están dentro de otra. En `folder`, `"folder": "told"` la muestra solo en las carpetas que tu complemento nombra en `folders` de `ui.setItems`, no en lo que está debajo de ellas, y en ninguna hasta que las nombre. Una opción con `folder` aparece solo donde tu complemento puede leer.

### blocks

No tiene `id`.

| Campo | Descripción |
| :-- | :-- |
| `language` | Lenguaje del bloque de código: el identificador del plugin, dos puntos y un nombre. |
| `entry` | Archivo HTML que muestra el bloque en el documento. |
| `window` | Archivo HTML de la ventana para modificarlo. |
| `picture` | Archivo HTML que dibuja el bloque para imprimir y exportar. |
| `starter` | Contenido inicial de un bloque nuevo. Máximo 2000 caracteres. |

### settings

| Campo | Descripción |
| :-- | :-- |
| `kind` | `toggle`, `choice`, `text`, `number`, `folder`, `list` o `secret`. |
| `hint` | Texto de ayuda. Máximo 200 caracteres. |
| `default` | Valor inicial. Obligatorio en `toggle`, `choice`, `text` y `number`. |
| `options` | Opciones de `choice`, cada una con `id` y `title`. |
| `min`, `max`, `step` | Límites e intervalo de `number`. |
| `host` | En `secret`, el sitio al que Tisty puede enviar la clave. |

### captures

| Campo | Descripción |
| :-- | :-- |
| `icon` | [Icono](#iconos) del modo. |
| `hint` | Texto de ayuda del campo. |
| `to` | Texto que indica dónde se guarda lo escrito. |
| `most` | Cantidad máxima de caracteres. |
| `shortcut` | `true` si el modo puede tener un atajo propio. La persona elige las teclas en Configuración; hasta entonces no tiene ninguno. |

### sheets

No tiene `id` ni `title`.

| Campo | Descripción |
| :-- | :-- |
| `kind` | Tipo de documento que muestra. |
| `entry` | Archivo HTML de la hoja. |
| `row` | Entrada del tipo en la barra lateral y en la paleta de comandos, con su `title` y su [`icon`](#iconos). Tisty la dibuja mientras tu plugin muestre el tipo. Abre el documento de ese tipo y lo crea si no hay ninguno; en el diario, abre la página de hoy. Su título se traduce en `sheets`, por `kind`. |
| `menu` | Hasta 3 comandos para el menú de esa entrada. |
| `panel` | `shown`, para conservar el panel derecho del documento, o `hidden` (predeterminado). |
| `hides` | Opciones que se quitan del menú del documento: `new-page`, `move`, `duplicate`, `languages` y `width`. |

Ningún plugin puede ocultar las opciones que conservan lo escrito: copiar, exportar, bloquear, archivar, eliminar, las versiones anteriores y ver el documento como Markdown. Si el plugin falla, se apaga o se quita, o si la persona pide ver el documento como Markdown, todo vuelve.

### create

| Campo | Descripción |
| :-- | :-- |
| `language` | Lenguaje del bloque que se crea. |
| `folder` | Se acepta por compatibilidad: no hace nada. |
| `starts` | Modelos disponibles, cada uno con `id`, `title` y el archivo (`source`). |

### cards y trees

Muestran la carpeta de agentes. `root` es siempre `agents`. Una tarjeta tiene además `entry`, su archivo HTML, y puede indicar en `shows` qué dibuja por su cuenta: `proposal`, el cambio de un agente que espera a la persona, que requiere `agents.resolve`. Sin eso, Tisty avisa de ese cambio debajo del documento. Con `"reading": true`, el documento se abre para leer, y la tarjeta lo abre para escribir con [`card.setEditing`](api.md). Sin eso, el documento se abre para escribir. Las filas se declaran con `sections`, `states`, `notes` y `actions`, y se envían con [`tree.show`](api.md). Una sección y un documento pueden llevar un [icono](#iconos) (`icon`), que es opcional. Una tarjeta admite también `panel` y `hides`, como una [hoja](#sheets), y `ahead`, hasta 3 llamadas de lectura que Tisty hace por adelantado sobre el documento de la tarjeta. Con la API 1.1, `ahead` admite también `mirror.list` y `reviews.list`: la tarjeta recibe esa respuesta cuando pide exactamente `{ of: { doc: id } }`.

Un árbol define además cómo se ve la carpeta y qué se abre con ella. Todo es opcional.

| Campo | Contenido |
| :-- | :-- |
| `folder` | Nombre (`title`), `icon` y color (`hue`) de la carpeta. Sin `icon` o `hue`, conserva los que le da Tisty. |
| `page` | Archivo HTML que la persona ve al abrir la carpeta. |
| `opens` | Identificadores de lo que se le puede pedir a la página que abra, como un formulario. Un comando lo abre con [`ui.open`](api.md) y `page`. |
| `hides` | Opciones que se quitan de los menús de la carpeta: `new-doc`, `new-folder`, `import`, `rename`, `move` y `pack`. |

Con `page`, la carpeta aparece en la barra lateral aunque todavía no se haya creado. La página sabe qué abrir por [`folder.changed`](api.md). Los 44 píxeles de arriba mueven la ventana, como en una vista con encabezado propio. Si la página rompe su conexión con Tisty o no responde en 10 segundos, o el plugin se apaga o se quita, la carpeta se abre como cualquier otra. Lo mismo ocurre si un error de tu código deja la página vacía al abrirse: la carpeta `sdk` de la plantilla se lo indica a Tisty. Cuando la página ya muestra algo, se queda, así que explica ahí a la persona qué salió mal.

Ningún plugin puede quitar las opciones para ocultar, archivar o eliminar la carpeta.

## accounts

Desde la API 1.1. El permiso `network.signIn`, dentro de `permissions`, nombra en `accounts` los servicios donde la persona puede iniciar sesión con [`network.signIn`](api.md). Admite de 1 a 5 servicios.

```json
{
  "id": "network.signIn",
  "required": false,
  "accounts": [
    {
      "signInAt": "https://example.com/oauth/authorize",
      "keyFrom": "https://example.com/oauth/token",
      "hosts": ["api.example.com"]
    }
  ],
  "why": "Mostrar lo que tienes en tu cuenta."
}
```

| Campo | Descripción |
| :-- | :-- |
| `signInAt` | Dirección donde la persona inicia sesión. No la comparten dos servicios. |
| `keyFrom` | Dirección de la que sale la clave. |
| `hosts` | De 1 a 5 hosts, sin repetir, a los que va la clave. |

Las dos direcciones empiezan con `https://` y no llevan puerto, usuario, `?` ni `#`. Cada host, en las direcciones y en `hosts`, es un nombre de dominio, no una dirección IP ni `localhost`, y en `hosts` va en minúsculas. Un servicio con un nombre de la red de la persona, como uno terminado en `.local`, nunca se le da al plugin.

## Iconos

`puzzle`, `grid`, `list`, `chart`, `calendar`, `star`, `bolt`, `book`, `layout`, `code`, `table`, `kanban`, `flag`, `tag`, `clock`, `map`, `bell`, `pencil`, `leaf`, `network`, `robot`, `idea`, `book-heart`, `graph`, `wand`, `hook`, `list-check`, `brain`, `shapes`, `pause`, `refresh` y `download`.

## Límites

| Elemento | Máximo |
| :-- | :-- |
| Comandos | 30 |
| Opciones de menú | 20 |
| Ajustes | 20 |
| Bloques | 10 |
| Tipos de documento | 10 |
| Vistas, hojas, tarjetas y modos de captura | 5 de cada uno |
| Título de un elemento | 60 caracteres |
| Motivo de un permiso | 200 caracteres |
| Archivos del paquete | 2000 |
| Paquete comprimido | 2 MB |
