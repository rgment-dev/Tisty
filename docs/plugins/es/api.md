# Referencia de la API

Las llamadas de la API están agrupadas por tema. La mayoría las hace el plugin a Tisty con `call`. Las demás las hace Tisty al plugin, que las recibe con `onAsked` u `onCommands`.

Si no sabes cuál necesitas, empieza por [Qué quieres hacer](que-quieres-hacer.md).

<!-- reference:groups -->

La tabla de temas se muestra en la [guía web](https://plugins.tisty.app/es/api), y se genera a partir de [`openrpc.json`](https://github.com/rgment-dev/Tisty/blob/main/packages/tisty-api/contract/openrpc.json). En el repositorio, los textos de cada llamada están en [`reference/es`](https://github.com/rgment-dev/Tisty/tree/main/docs/plugins/reference/es).

## Cómo leer una ficha

Cada llamada indica:

- **Permiso:** el que el plugin necesita y su [nivel de riesgo](permisos.md#niveles-de-riesgo).
- **Desde:** la versión de la API en la que apareció.
- **Parámetros y respuesta:** con su tipo. Los tipos propios de cada tema están al final de su página.
- **Límites:** cuántas veces se puede usar y cuánto puede tardar.
- **Errores:** los motivos por los que Tisty puede rechazarla. [Errores y límites](errores.md) los explica todos.

## Formatos comunes

| Dato | Formato |
| :-- | :-- |
| Identificador | Texto. Trátalo como un valor opaco y no lo construyas. |
| Día | `2026-12-21` |
| Día con hora | `2026-12-21T09:30`, en la zona horaria del equipo |
| Instante | `2026-12-21T18:08:00Z` |

## Especificación OpenRPC

La API completa está disponible en formato [OpenRPC](https://open-rpc.org), para generar código o usarla con otras herramientas: [`openrpc.json`](https://plugins.tisty.app/openrpc.json).

El contrato está escrito en OpenRPC 1.3.2, y sus tipos, en JSON Schema draft-07. Los mensajes entre Tisty y el plugin son de JSON-RPC 2.0, con tres límites: van de uno en uno, sin lotes; su `id` es un número entero, nunca un texto; y los parámetros van por nombre, nunca por posición. El `sdk/` ya los escribe así.
