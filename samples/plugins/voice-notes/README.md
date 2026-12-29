# Voice notes

A plugin for [Tisty](https://www.tisty.app/) that keeps your recordings in a
document of its own, under the day you add them, and plays them there.

Choose a sound file, write what it is about, and save it. What you have not
saved waits for you if you close it. The plugin connects to nothing.

Without the permission to take a file, you can still write notes. Without the one
to know your activity, only the count of days is missing.

## How it works

| File | What it shows |
| :-- | :-- |
| `manifest.json` | A type of document written by days, and its sheet, with a row in the sidebar |
| `src/sheet.ts` | `draftFor`, of `sdk/draft.ts`, for an entry that is not there yet |
| `src/api/sound.ts` | `places.ask` for one time, and `files.add` |
| `src/api/notes.ts` | `docs.draw`, which brings the player of each recording, and `activity.get` |

## Develop

Requires [Node.js](https://nodejs.org) 22.18 or later, and Edge or Chrome for the
tests.

```sh
npm install
npm run build    # builds the plugin in package/
npm run check    # runs the tests and every check of the directory
```

## Licence

[MIT](LICENSE), `sdk/` included.
