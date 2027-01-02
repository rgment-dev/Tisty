# Folder mirror

A plugin for [Tisty](https://www.tisty.app/) that keeps one of your folders and
a folder of this computer the same, as Markdown files.

Choose the folder of Tisty, choose a folder of this computer, and start. Each
document is a file there from then on, and what changes on either side changes
on the other. A new file there becomes a document too. When both sides change
the same words, Tisty asks.

Its view says how each file stands. From there you pause it, bring it up to
date, or stop it, and both sides stay as they are.

Three permissions are apart, and each one lost takes away only what it names:

- `docs.read` shows the name of each file, which may say what is in it. Without
  it the mirror goes on and its view only counts the documents. With no names
  there is no row to show versions in.
- `history.read` lists the earlier versions of a document.
- `history.restore` proposes to go back to one. Tisty shows how it differs, and
  the person decides.

## How it works

| File | What it shows |
| :-- | :-- |
| `manifest.json` | What the mirror needs, and what is only an extra |
| `src/api/mirror.ts` | `places.ask` and `mirror.*`, both ways, with `new` for the files with no document |
| `src/api/history.ts` | `history.list` and `history.restore`, which know nothing of the mirror |
| `src/core/mirror.ts` | What can be done now, as `mirror.list` says in `may` |
| `src/ui/files.ts` | How each file stands, in the words of Tisty |
| `src/ui/versions.ts` | The versions of a document, only with leave to show them |

## Develop

Requires [Node.js](https://nodejs.org) 22.18 or later, and Edge or Chrome for
the tests.

```sh
npm install
npm run build    # builds the plugin in package/
npm run check    # tests and checks; the directory looks at more when you send it
```

## Licence

[MIT](LICENSE), `sdk/` included.
