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
| `answers` | Sets the answer to a call: a value or a function |
| `without` | Takes permissions away, to test a refusal |
| `language` | Chooses the language |

| Function | Use |
| :-- | :-- |
| `mine.open("view.html")` | Opens a view, a block or a sheet |
| `mine.command("count", { doc })` | Runs a command |
| `mine.ask(view, "events.changed", …)` | Sends an event to the plugin |
| `mine.asked("tasks.create")` | Returns a list with each time the plugin made that call and its parameters |
| `refuses("busy")` | Answers with a refusal |
| `eventually(…)` | Waits until a condition is met |

## Test a refusal

The person can take back any permission, so each call needs one test with the permission and another without it:

```ts
const mine = await tisty(t, { without: ["tasks.write"] });
assert.equal(await mine.command("add-review"), false);
```

Sometimes, without the permission an earlier call is refused too, and the one you want to test is never made. For example, `docs.list` and `docs.get` both use `docs.read`. In that case, keep the permission and refuse only that call in `answers`. Import `refuses` from `sdk/simulated.mjs`:

```ts
const mine = await tisty(t, {
  answers: { "docs.list": DOCS, "docs.get": refuses("denied") },
});
```

`DOCS` is the list your test prepares.

## What it does not check

The simulated Tisty is not the application. Before publishing, install the plugin in Tisty and look at the interface, the menus and the notices.

## Full check

```sh
npm run check
```

This command builds the plugin, runs all the tests and checks the structure, the types, the size, the licences and the isolation. Of the permissions, it checks that the manifest asks for the ones the plugin uses and for no others.

It does not check the scope of each permission (`folder`, `list`, `hosts`), the names of the files or the length of some texts, among other things. It says so at the end. Tisty does check them when you install the `package` folder, so install it before publishing.

The directory requires it to end without errors on Windows and macOS.
