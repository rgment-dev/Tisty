# Keep the plugin up to date

The API and Tisty share their major version. A plugin created for the API 1.1 works in Tisty 1.62 and in every later version 1.

## Compatibility

The manifest states two versions:

| Field | Meaning |
| :-- | :-- |
| `api` | The version of the API the plugin was written for |
| `tisty` | The first version of Tisty it works in, such as `>=1.62.0` |

| API | First Tisty |
| :-- | :-- |
| 1.0 | 1.61.0 |
| 1.1 | 1.62.0 |

Within the same major version, no call is removed or restricted. Anything to be removed in the next one is announced first: `npm run check` points it out and says what to use instead.

## Update the SDK

The folder `sdk/` belongs to Tisty. To get the last published version:

```sh
npm run update
npm run check
```

Review the changes before you commit them.

Do not change the files in `sdk/`, because the directory's review rejects a modified SDK:

- To add a function, create a file in `src/` that uses it.
- To change a style, write it in your own style sheet.

If you already changed a file, the update stops. `npm run update -- --anyway` replaces those files and discards your changes.

## Move from the API 1.0 to the 1.1

A plugin of the API 1.0 keeps working with no change. Move it to use what is new:

1. Run `npm run update` and `npm run check`. The check names each call and permission that was replaced, and what to use instead. They are only warnings: what was replaced works in every version 1.
2. Change the calls you want. [API changes](changes.md) lists them all.
3. In `manifest.json`, write `"api": "1.1.0"` and `"tisty": ">=1.62.0"`. If you use a call of the 1.1 and the manifest still says 1.0, the check fails.
4. In `CHANGELOG.md`, say which permissions are new and what for. Each person reviews them when they update.

Whoever has Tisty 1.61 keeps the last version of the plugin that works there.
