# Mantener el plugin al día

La API y Tisty comparten la versión principal. Un plugin creado para la API 1.0 funciona en Tisty 1.61 y en todas las versiones 1 posteriores.

## Compatibilidad

El manifiesto indica dos versiones:

| Campo | Significado |
| :-- | :-- |
| `api` | La versión de la API para la que se escribió el plugin |
| `tisty` | La primera versión de Tisty en la que funciona, como `>=1.61.0` |

| API | Primera versión de Tisty |
| :-- | :-- |
| 1.0 | 1.61.0 |
| 1.1 | 1.62.0, ahora en su candidata |

Dentro de una misma versión principal, no se elimina ni se restringe ninguna llamada. Lo que dejará de existir en la siguiente se anuncia antes: `npm run check` lo indica y dice qué usar en su lugar.

## Actualizar el SDK

La carpeta `sdk/` es de Tisty. Para obtener la última versión publicada:

```sh
npm run update
npm run check
```

Revisa los cambios antes de guardarlos en Git.

No modifiques los archivos de `sdk/`, porque la revisión del directorio rechaza un SDK modificado:

- Para agregar una función, crea un archivo en `src/` que la use.
- Para cambiar un estilo, escríbelo en tu propia hoja de estilos.

Si ya modificaste un archivo, la actualización se detiene. `npm run update -- --anyway` reemplaza esos archivos y descarta tus cambios.

## Probar la API 1.1

La API 1.1 llega con Tisty 1.62, que por ahora es una candidata. Tisty 1.61 no instala un plugin que pide la 1.1.

1. Instala la candidata de Tisty 1.62 desde sus [versiones publicadas](https://github.com/rgment-dev/Tisty/releases), marcada como **Pre-release**.
2. Crea el proyecto con la versión del creador para la candidata:

   ```sh
   npm create tisty-plugin@next mi-plugin
   ```

Sin `@next`, el creador sigue haciendo un plugin para la API 1.0, que funciona en Tisty 1.61 y en la candidata.

Para probarla en un plugin que ya tienes, reemplaza su carpeta `sdk/` por la de un proyecto creado con `@next`. `npm run update` traerá el SDK de la 1.1 cuando salga Tisty 1.62.

## Pasar de la API 1.0 a la 1.1

Un plugin de la API 1.0 sigue funcionando sin ningún cambio. Pásalo para usar lo nuevo:

1. Trae el SDK de la 1.1, con `npm run update` o [como en la candidata](#probar-la-api-11), y ejecuta `npm run check`. La revisión nombra cada llamada y cada permiso reemplazados, y dice qué usar en su lugar. Son solo avisos: lo reemplazado funciona en todas las versiones 1.
2. Cambia las llamadas que quieras. [Cambios de la API](cambios.md) las muestra todas.
3. En `manifest.json`, escribe `"api": "1.1.0"` y `"tisty": ">=1.62.0"`. Si usas una llamada de la 1.1 y el manifiesto todavía dice 1.0, la revisión falla.
4. En `CHANGELOG.md`, di qué permisos son nuevos y para qué. Un permiso obligatorio nuevo pone el plugin en pausa hasta que la persona responda.

Los cambios más comunes:

| Si usabas | Ahora |
| :-- | :-- |
| `linked.ask`, `linked.list` y `linked.get` | `places.ask`, `files.list` y `files.read` |
| `linked.propose` | `mirror.set` |
| `block.hold` y `sheet.hold` | `drafts.hold` |
| La posición de una entrada, como `3.1`, para nombrarla | El id que trae cada entrada, que no cambia aunque cambie el documento |
| `events.changed` para volver a leer | `watch`, de `sdk/live.ts` |
| `agents.*` | Las piezas generales: `docs.*`, `mirror.*`, `reviews.*`, `history.*` y `activity.get` |

Quien tenga Tisty 1.61 conserva la última versión del plugin que funciona ahí.
