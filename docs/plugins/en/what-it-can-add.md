# What a plugin can add

A plugin can add one or more features to Tisty. Each one is declared in `contributes`, inside `manifest.json`, and requires a permission. The exception is the theme, which is declared in `theme` and requires none.

## Choose the feature you need

| To… | Use | Permission |
| :-- | :-- | :-- |
| Show information on a page of its own | [View](#views) | `ui.views` |
| Run an action from the palette | [Command](#commands) | `ui.commands` |
| Add an option to the menu of a document, a task, a folder or a list | [Menu option](#menu-options) | `ui.bars` and `ui.commands` |
| Show interactive content inside a document | [Block](#blocks) | `ui.blocks` |
| Show a type of document with an interface of its own | [Sheet](#sheets) | `ui.sheets` and `docs.read`, limited to the type of document of the plugin |
| Receive text from the quick capture | [Capture mode](#capture-modes) | `ui.capture` |
| Offer blocks already started | [Template](#templates) | `ui.blocks` |
| Let the person configure the plugin | [Settings](#settings) | `settings.own` |
| Change the colours of Tisty | Theme (`theme`) | None |

## Views

A view is a page with its own entry in the sidebar. Next to its name it can show a number, such as how many tasks are pending.

```json
"views": [{ "id": "open", "title": "Open tasks", "icon": "list", "entry": "view.html" }]
```

A plugin can have up to 5 views.

### A view beside a document

The person can open the view beside the document or the task they are looking at. If the plugin has permission to read it, it gets its id in `near`:

```ts
const { near } = await hello;
```

In that `hello`, `beside` is `true`. Tisty puts the title and the button that closes it, so do not draw another.

If the person goes to another document or task, the view stays and is told of it. `near` is left out when nothing is open or the plugin may not read it:

```ts
onAsked("view.changed", ({ near }) => show(near));
```

To take the person from the menu of a document to your view, declare a [menu option](#menu-options) and open the view from its command, with the permission `ui.open`:

```ts
await call("ui.open", { kind: "view", id: "open", beside: true });
```

## Commands

A command is an action the person runs from the palette. It can create a task, change a document or show a notice. While it runs, it can open one of the plugin's views once: wait for `ui.open` with `await` before the command ends.

```json
"commands": [{ "id": "add-review", "title": "Add a task to review the open ones" }]
```

```ts
onCommands({ "add-review": addReview });
```

If the command fails, Tisty tells the person. A plugin can have up to 30 commands.

## Menu options

A menu option runs one of the plugin's commands on the selected item. The field `where` says in which menu it appears: `doc`, `task`, `folder`, `list` or `view`.

```json
"commands": [{ "id": "count", "title": "Count its words" }],
"bars": [{ "id": "count", "title": "Count its words", "where": "doc", "command": "count" }]
```

The option appears only if the plugin has permission to read that item. A plugin can have up to 20.

## Blocks

A block shows interactive content inside a document. Its content is saved as text in the same document, inside a code block, and can be read in any Markdown editor:

````text
```my-plugin:steps
[x] Buy paint
[ ] Paint
```
````

```json
"blocks": [{
  "language": "my-plugin:steps",
  "title": "Steps",
  "entry": "block.html",
  "window": "edit.html",
  "starter": "[ ] First step"
}]
```

- `entry` shows the block in the document, as read-only.
- `window` opens a window to change it. To save the changes, the plugin needs `blocks.write`.
- `starter` is the initial content of a new block.

A plugin can have up to 10 blocks.

## Sheets

A sheet replaces the usual view of a document with a page of the plugin. It suits a type of document of your own, such as a recipe with its ingredients on one side. The document is still Markdown: without the plugin, it opens like any other.

First declare the type in `documents`, at the root of the manifest. Then the sheet that shows it, in `contributes`:

```json
"documents": [{
  "kind": "my-plugin/recipe",
  "title": "Recipe",
  "marker": { "field": "kind", "value": "my-plugin/recipe" },
  "madeBy": "person",
  "write": { "mode": "free", "rewrite": "yes", "attach": true }
}]
```

```json
"sheets": [{ "kind": "my-plugin/recipe", "entry": "sheet.html" }]
```

The permission `ui.sheets` carries that same `kind`. A document is of that type if its header says `kind: my-plugin/recipe`. A plugin can have up to 5 sheets.

## Capture modes

A capture mode adds a destination to the quick capture, the field that opens from any program. The plugin receives what the person writes in that mode, and no task is created.

```json
"captures": [{ "id": "quote", "title": "Quote", "icon": "book", "hint": "Write a quote", "to": "Quotes", "most": 500 }]
```

```ts
onAsked("capture.keep", async ({ text }) => {
  await saveQuote(text);
});
```

A plugin can have up to 5 modes.

## Templates

A template is the initial content of one of the plugin's blocks, kept in a file inside `starts/`. The person chooses it when creating a document or inserting a block, and does not start from scratch.

```json
"create": [{
  "id": "steps",
  "title": "New steps",
  "language": "my-plugin:steps",
  "starts": [{ "id": "move", "title": "Moving house", "source": "starts/move.txt" }]
}]
```

## Settings

Settings appear in **Settings › Plugins**. They can be a switch, a list of options, a text, a number, a folder, a task list or a key.

To let the person choose a folder of Tisty, use a setting of kind `folder`. `settings.get` gives you its id, or `null` until they choose one, and you do not need to ask to read their documents. A folder of the computer is chosen with `places.ask`.

Keys are stored in the system and the plugin cannot read them. When it needs to use one, Tisty sends it directly to the site declared in the manifest.

## Folder of agents

A plugin can also show cards (`cards`) and rows in the sidebar (`trees`) for the **Agents** folder, which holds what the person prepares for their AI agents: rules, which are instructions they always follow; skills, which are guides for a specific task; and hooks, which are scripts that run by themselves at certain moments. It can also show a page of its own when the person opens the folder. They are used only if the person chooses that plugin to show the folder.

## Examples

The code of the official plugins is public:

| Plugin | What it adds |
| :-- | :-- |
| [Agents](https://github.com/rgment-dev/tisty-plugin-agents) | Commands, and the cards and rows of the **Agents** folder |
| [Brainsty](https://github.com/rgment-dev/tisty-plugin-brainsty) | A view |
| [Diagrams](https://github.com/rgment-dev/tisty-plugin-diagrams) | A block, with its editing window, and templates |
| [Diary](https://github.com/rgment-dev/tisty-plugin-diary) | A sheet and a capture mode |
| [Ideas](https://github.com/rgment-dev/tisty-plugin-ideas) | A sheet and a capture mode |
