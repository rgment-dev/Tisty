# Keep the plugin up to date

The API and Tisty share their major version. A plugin created for the API 1.0 works in Tisty 1.61 and in every later version 1.

## Compatibility

The manifest states two versions:

| Field | Meaning |
| :-- | :-- |
| `api` | The version of the API the plugin was written for |
| `tisty` | The first version of Tisty it works in, such as `>=1.61.0` |

| API | First Tisty |
| :-- | :-- |
| 1.0 | 1.61.0 |
| 1.1 | 1.62.0, now in its candidate |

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

## Try the API 1.1

The API 1.1 comes with Tisty 1.62, which for now is a candidate. Tisty 1.61 does not install a plugin that asks for the 1.1.

1. Install the candidate of Tisty 1.62 from its [releases](https://github.com/rgment-dev/Tisty/releases), marked **Pre-release**.
2. Create the project with the creator's version for the candidate:

   ```sh
   npm create tisty-plugin@next my-plugin
   ```

Without `@next`, the creator still makes a plugin for the API 1.0, which works in Tisty 1.61 and in the candidate.

To try it in a plugin you already have, replace its folder `sdk/` with the one of a project created with `@next`. `npm run update` will bring the SDK of the 1.1 when Tisty 1.62 is out.

## Move from the API 1.0 to the 1.1

A plugin of the API 1.0 keeps working with no change. Move it to use what is new:

1. Bring the SDK of the 1.1, with `npm run update` or [as in the candidate](#try-the-api-11), and run `npm run check`. The check names each call and permission that was replaced, and what to use instead. They are only warnings: what was replaced works in every version 1.
2. Change the calls you want. [API changes](changes.md) lists them all.
3. In `manifest.json`, write `"api": "1.1.0"` and `"tisty": ">=1.62.0"`. If you use a call of the 1.1 and the manifest still says 1.0, the check fails.
4. In `CHANGELOG.md`, say which permissions are new and what for. A new required permission pauses the plugin until the person answers.

The most common changes:

| If you used | Now |
| :-- | :-- |
| `linked.ask`, `linked.list` and `linked.get` | `places.ask`, `files.list` and `files.read` |
| `linked.propose` | `mirror.set` |
| `block.hold` and `sheet.hold` | `drafts.hold` |
| The place of an entry, such as `3.1`, to name it | The id each entry brings, which stays the same as the document changes |
| `events.changed` to read again | `watch`, from `sdk/live.ts` |
| `agents.*` | The general pieces: `docs.*`, `mirror.*`, `reviews.*`, `history.*` and `activity.get` |

Whoever has Tisty 1.61 keeps the last version of the plugin that works there.
