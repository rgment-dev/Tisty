# Calendar

A plugin for [Tisty](https://www.tisty.app/) that shows a month with your open
tasks on their days.

Drag a task to another day, or press Alt and an arrow on it. Tick it when it is
done, or press it to open it. Moving a task changes the day it is for, and leaves
its deadline alone.

You can also look at the events of a calendar file (`.ics`) beside your tasks,
for as long as the view is open, and be told each morning how many tasks the day
has. The plugin connects to nothing.

Each of those has a permission of its own. Take one away and the rest still
works.

## How it works

| File | What it shows |
| :-- | :-- |
| `src/api/tasks.ts` | `tasks.update` and `tasks.close` |
| `src/api/events.ts` | `places.ask` for one time, and `files.read` as `events`: Tisty reads the format |
| `src/api/morning.ts` | `clock.set`, for each day at nine, and `clock.list`, so nothing is kept apart |
| `src/index.ts` | `clock.rang`, which comes with no view open |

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
