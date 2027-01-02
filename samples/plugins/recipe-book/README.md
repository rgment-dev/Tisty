# Recipe book

A plugin for [Tisty](https://www.tisty.app/) that keeps your recipes as
documents and shows each one with its ingredients at the side.

- Make a recipe, or bring one from a Word, HTML, Markdown or text file.
- Add a photo, and note the day you cooked it.
- Add what it takes to your tasks.
- Keep a version, and go back to an earlier one.

What you write is held by Tisty until you save it, so closing the recipe loses
nothing. A recipe is a document of yours: without the plugin it opens as any
other. The plugin connects to nothing.

Each of those has a permission of its own. Take one away and the rest still
works.

## How it works

| File | What it shows |
| :-- | :-- |
| `manifest.json` | A type of document of its own, and the sheet that shows it |
| `src/sheet.ts` | `draftFor`, of `sdk/draft.ts`: hold, find what was left, save and let go |
| `src/api/files.ts` | `files.read` as Markdown, whatever the format, and `files.add` |
| `src/api/recipes.ts` | `docs.createFolder` and `docs.setFields` |
| `src/api/versions.ts` | `history.*`: Tisty shows the versions, and the person decides |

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
