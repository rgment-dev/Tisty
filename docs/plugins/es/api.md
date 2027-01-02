# Referencia de la API

Las llamadas de la API están agrupadas por tema. La mayoría las hace el plugin a Tisty con `call`. Las demás las hace Tisty al plugin, que las recibe con `onAsked` u `onCommands`.

Si no sabes cuál necesitas, empieza por [Qué quieres hacer](que-quieres-hacer.md).

<!-- reference:groups -->

Este archivo no incluye la tabla de temas ni las fichas: están en la [guía web](https://plugins.tisty.app/es/api). Para leer los parámetros y la respuesta de cada llamada sin la web, abre `sdk/types/1.1.d.ts` en tu plugin; `sdk/api.d.ts` lleva a ese archivo. En el repositorio, qué hace cada llamada está en [`reference/es`](https://github.com/rgment-dev/Tisty/tree/main/docs/plugins/reference/es).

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
