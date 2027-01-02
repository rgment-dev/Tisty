# Text folder

A plugin for [Tisty](https://www.tisty.app/) that brings the texts of a folder
of this computer, each one as a document.

Choose the folder, and then where in Tisty its documents go. What changes in a
file changes in its document too. It goes one way: nothing is written in that
folder, and the plugin connects to nothing.

It is the shortest there is of its kind: one permission to bring files, one view
and one button.

## How it works

Tisty watches the folder, reads each file with text and keeps the documents. One
of Markdown or plain text comes as it is, and any other, as a table or a script,
as a block of code. The plugin only asks for it, once.

| File | What it shows |
| :-- | :-- |
| `manifest.json` | `mirror.in` alone: it cannot write in the folder, nor read your documents |
| `src/api/texts.ts` | `places.ask` and then `mirror.set` one way in, with no `to`: the person says where the documents go |
| `src/core/texts.ts` | What `mirror.list` tells a plugin that may not read documents |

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
