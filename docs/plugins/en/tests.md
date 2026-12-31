# Tests

A plugin has three kinds of tests. All three are needed to publish it in the directory, and together they must run at least 80 % of its code.

| Folder | What it checks |
| :-- | :-- |
| `tests/unit/` | The rules and texts of the plugin, with no interface |
| `tests/integration/` | Each call to Tisty, when it answers and when it refuses |
| `tests/e2e/` | What the person does, from beginning to end |

## Run the tests

```sh
npm run build
npm test
```

The integration and e2e tests open the built plugin in Edge or Chrome, with a simulated Tisty. That is why you have to build first.

## Simulated Tisty

`tisty` opens the plugin with the same isolation and the same permissions as the application:

```ts
import { tisty } from "../../sdk/simulated.mjs";

test("the command adds a task", async (t) => {
  const mine = await tisty(t, { answers: { "tasks.list": { items: [], next: null } } });
  assert.equal(await mine.command("add-review"), true);
  assert.equal(mine.asked("tasks.create").length, 1);
});
```

| Option | Use |
| :-- | :-- |
| `answers` | Sets the answer to a call: a value or a function. A call the simulated Tisty has no answer for, such as those of `history.*`, is refused until you set one here |
| `without` | Takes permissions away, to test a refusal |
| `language` | Chooses the language |

| Function | Use |
| :-- | :-- |
| `mine.open("view.html")` | Opens a view, a block or a sheet |
| `mine.open("view.html", { near: "2026-01-01-trip.md" })` | Opens a view as if the person had that document open. The plugin is told only if it may read it |
| `mine.command("count", { doc })` | Runs a command |
| `mine.ask(view, "events.changed", …)` | Sends an event to the plugin |
| `mine.change(view, "tasks.list", value)` | Tells the page that what it reads with `watch` changed, and gives it the new answer. Since the API 1.1 |
| `mine.calls` | The list of every call the plugin made, in order |
| `mine.asked("tasks.create")` | Returns a list with each time the plugin made that call and its parameters |
| `refuses("busy")` | Answers with a refusal |
| `eventually(…)` | Waits until a condition is met |

## Test a refusal

The person can take back any permission, so each call needs one test with the permission and another without it:

```ts
const mine = await tisty(t, { without: ["tasks.write"] });
assert.equal(await mine.command("add-review"), false);
```

`npm run check` requires each call that needs a permission to be refused with `denied` in some integration test: use `without`, or `refuses("denied")` as its answer. Another refusal, such as `busy`, does not count.

Each refusal brings the sentence Tisty would show, and in the tests it is a sample one. That is why `saidOf` returns it, and not the text you prepared for when there is none.

## What it does not check

The simulated Tisty is not the application. Before publishing, install the plugin in Tisty and look at the interface, the menus and the notices.

- It does not require a click before a call that asks the person.
- It does not tell `watch` of what the plugin changes. After a call that writes, wait for it with `eventually` and send the new value with `mine.change`.

## Full check

```sh
npm run check
```

This command builds the plugin, runs all the tests and checks the structure, the types, the size, the permissions, the licences and the isolation. The directory requires it to end without errors on Windows and macOS.
