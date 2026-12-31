# Plugins de Tisty

Los plugins agregan funciones a Tisty: páginas, comandos, bloques para los documentos y conexiones con otros servicios. Puedes crear uno para tu propio uso o publicarlo en el directorio de Tisty.

Un plugin es solo una página y un manifiesto: no necesita un servidor ni un programa propio, porque la API y su SDK le dan todo lo que usa.

Para empezar necesitas Node.js 22.18, Git, Tisty 1.61, Edge o Chrome y conocimientos básicos de TypeScript.

Cada llamada de la API es una pieza suelta con su propio permiso. Tú combinas las que necesites, y Tisty hace lo difícil: mantener archivos al día, guardar versiones, unir cambios y preguntarle a la persona.

## Qué es Tisty

Tisty es una aplicación de escritorio para Windows y macOS, y para Linux en versión beta. Guarda las tareas y los documentos de una persona en su propio equipo. Si ella quiere, sus agentes de IA también pueden trabajar ahí.

| Palabra | Qué significa |
| :-- | :-- |
| **Tarea** | Algo por hacer. Puede tener pasos, notas y una página. Al completarla, pasa al archivo. |
| **Documento** | Un texto en Markdown para conservar y consultar. |
| **Lista** | Agrupa tareas. |
| **Carpeta** | Agrupa documentos. |
| **Paleta de acciones** | Un buscador de acciones. Se abre con `Ctrl`/`⌘` + `Shift` + `P`. |
| **Captura rápida** | Un campo pequeño para anotar algo desde cualquier programa, sin abrir la ventana de Tisty. |
| **Complemento** | El nombre que recibe un plugin dentro de la aplicación. |

Para usarlo por primera vez, lee la [ayuda de Tisty](https://www.tisty.app/es/ayuda/).

## Por dónde empezar

| Si quieres… | Lee |
| :-- | :-- |
| Crear un plugin y verlo en Tisty | [Crea tu primer plugin](primer-plugin.md) |
| Saber cómo hacer lo que tienes en mente | [Qué quieres hacer](que-quieres-hacer.md) |
| Entender cómo se ejecuta y qué límites tiene | [Cómo funciona un plugin](como-funciona.md) |
| Saber qué se permite publicar | [Reglas para los plugins](reglas.md) |
| Elegir en qué parte de Tisty se ve | [Qué puede agregar un plugin](que-puede-agregar.md) |
| Publicarlo en el directorio | [Prepara tu plugin](preparar.md) |
| Consultar una llamada, un permiso o un error | [Referencia de la API](api.md) |

## Contenido

| Parte | Páginas |
| :-- | :-- |
| Empezar | [Crea tu primer plugin](primer-plugin.md) · [Cómo funciona un plugin](como-funciona.md) · [Reglas para los plugins](reglas.md) |
| Crear | [Qué quieres hacer](que-quieres-hacer.md) · [Ideas para empezar](ideas.md) · [Qué puede agregar un plugin](que-puede-agregar.md) · [Permisos](permisos.md) · [Comunicación con Tisty](comunicacion.md) · [Apariencia](apariencia.md) · [Idiomas](idiomas.md) · [Librerías](librerias.md) · [Pruebas](pruebas.md) · [Mantener el plugin al día](actualizar.md) |
| Publicar | [Prepara tu plugin](preparar.md) · [Propón tu plugin](proponer.md) · [Revisión](revision.md) · [Versiones nuevas y retiro](versiones.md) |
| Referencia | [Referencia de la API](api.md) · [Lista de permisos](lista-de-permisos.md) · [Errores y límites](errores.md) · [Manifiesto](manifiesto.md) · [SDK](sdk.md) · [Cambios de la API](cambios.md) |
| Para agentes | [Crear un plugin con un agente de IA](con-un-agente.md) |

## Plugins oficiales

Tisty mantiene cinco plugins con la misma API. Su código es público y sirve de ejemplo: [Agentes](https://github.com/rgment-dev/tisty-plugin-agents), [Brainsty](https://github.com/rgment-dev/tisty-plugin-brainsty), [Diagramas](https://github.com/rgment-dev/tisty-plugin-diagrams), [Diario](https://github.com/rgment-dev/tisty-plugin-diary) e [Ideas](https://github.com/rgment-dev/tisty-plugin-ideas).

## Ayuda

- Para resolver una duda, abre una [pregunta en GitHub](https://github.com/rgment-dev/Tisty/issues/new?template=question.yml).
- Para informar de una vulnerabilidad, sigue la [política de seguridad](https://github.com/rgment-dev/Tisty/blob/main/SECURITY.md). No abras un issue público.
