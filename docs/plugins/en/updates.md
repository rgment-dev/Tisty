# Keep the plugin up to date

The API and Tisty share their major version. A plugin created for the API 1.0 works in Tisty 1.61 and in every later version 1.

## Compatibility

The manifest states two versions:

| Field | Meaning |
| :-- | :-- |
| `api` | The version of the API the plugin was written for |
| `tisty` | The first version of Tisty it works in, such as `>=1.61.0` |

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

## Move from 1.0 to 1.1

It is not mandatory: a plugin for 1.0 works the same in Tisty 1.62. Move it if you want to use something new.

1. Update the SDK with `npm run update`.
2. In the manifest, write `"api": "1.1.0"` and `"tisty": ">=1.62.0"`.
3. Run `npm run check`. It points out each call and each permission that has a replacement.

| If you used | Now |
| :-- | :-- |
| `linked.ask`, `linked.list` and `linked.get` | `places.ask`, `files.list` and `files.read` |
| `linked.propose` | `mirror.set` |
| `block.hold` and `sheet.hold` | `drafts.hold` |
| The place of an entry, such as `3.1`, to name it | The id each entry brings, which stays the same as the document changes |
| `events.changed` to read again | `watch`, from `sdk/live.ts` |
| `agents.*` | The general pieces: `docs.*`, `mirror.*`, `reviews.*`, `history.*` and `activity.get` |

The replaced calls keep answering in every version 1. Since the permissions change, the plugin is paused until the person accepts the new ones.
