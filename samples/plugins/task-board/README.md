# Task board

A plugin for [Tisty](https://www.tisty.app/) that shows your tasks as a board,
with a column for each of your lists and one for what you did today.

Drag a task to another column to change its list, or to the last one to complete
it. With the keyboard, Alt and an arrow take a task and Enter leaves it, or choose
the column in its list. Tisty tells you what changed and lets you undo it.

The board keeps nothing of its own. Without the permission to change tasks or to
complete them, it still shows them, and only that move says why it cannot.

## How it works

| File | What it shows |
| :-- | :-- |
| `manifest.json` | One permission to read, and one apart for each kind of change |
| `src/view.ts` | `watch`, of `sdk/live.ts`: read once, and hear each change |
| `src/api/tasks.ts` | `tasks.update` and `tasks.close` |
| `src/ui/board.ts` | `dragging`, of `sdk/drag.ts`: what is taken and where it lands |
| `src/core/steps.ts` | What takes a task from one column to another |

## Develop

Requires [Node.js](https://nodejs.org) 22.18 or later, and Edge or Chrome for the
tests.

```sh
npm install
npm run build    # builds the plugin in package/
npm run check    # tests and checks; the directory looks at more when you send it
```

## Licence

[MIT](LICENSE), `sdk/` included.
