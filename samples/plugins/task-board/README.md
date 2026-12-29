# Task board

A plugin for [Tisty](https://www.tisty.app/) that shows your tasks as a board,
with a column for each of your lists and one for what you did today.

Drag a task to another column to change its list, or to the last one to complete
it. Each task also has a list to move it with the keyboard. Tisty tells you what
changed and lets you undo it.

The board keeps nothing of its own. Without the permission to change tasks or to
complete them, it still shows them, and only that move says why it cannot.

## How it works

| File | What it shows |
| :-- | :-- |
| `manifest.json` | One permission to read, and one apart for each kind of change |
| `src/api/live.ts` | `live.watch` and `live.changed`: read once, and hear each change |
| `src/api/tasks.ts` | `tasks.update` and `tasks.close` |
| `src/core/steps.ts` | What takes a task from one column to another |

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
