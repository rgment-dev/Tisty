# Folder mirror

A plugin for [Tisty](https://www.tisty.app/) that keeps a copy of one of your
folders as Markdown files, always up to date.

Choose the folder of Tisty, choose a folder of this computer, and start. Each
document is a file there from then on, and changes as you write. It goes one way:
what you change in the files never reaches your documents.

Its view says how each file stands. From there you pause it, bring it up to date,
or stop it, and the files stay as they are.

The plugin never reads what your documents say, and connects to nothing. Without
the permission to see what waits for you, you still decide it in Tisty itself.

## How it works

| File | What it shows |
| :-- | :-- |
| `manifest.json` | A setting of kind `folder`, so it asks to read no document |
| `src/api/mirror.ts` | `places.ask` and `mirror.*`, one way out |
| `src/core/mirror.ts` | What can be done now, as `mirror.list` says in `may` |
| `src/ui/files.ts` | How each file stands, in the words of Tisty |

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
