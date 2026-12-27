# API changes

## 1.1.0

It requires Tisty 1.61.0 or later. A plugin created for 1.0.0 works without changes, unless it creates skills or hooks without all their details, shows a document under `layout` `days` or uses `sheet.resize`.

- The manifest takes `icon`, the icon of the plugin.
- A section of a tree and a document sent with `tree.show` can carry an `icon`.
- A capture mode takes `shortcut`: the person picks the keys that open it.
- New icons: `wand`, `hook`, `list-check`, `brain` and `shapes`.
- `ui.open` takes `history`, which opens the earlier versions of a document.
- `ui.open` takes `section` with `settings`, which opens a page of the settings of Tisty: `agents`.
- `docs.openLink` opens a link of a document, right after the person presses.
- `docs.listEntries` returns a document by its entries: the days of a diary, the notes of the ideas sheet or the sections of any other.
- A sheet or a card says with `panel` whether the side panel of the document shows, and with `hides` which options its menu leaves out.
- A tree sets the name, the icon and the color of its folder with `folder`, the page that opens with it with `page` and `opens`, and with `hides` which options its menus leave out. The page is told of changes with `folder.changed`, and `ui.open` opens it with `page`.
- If an error leaves the page of a folder empty as it opens, the folder opens as any other one. It needs the `sdk` folder of this version.
- New calls: `agents.listDrafts` and `agents.resolveDraft`, for what the agents proposed and the person has not answered.
- `docs.draw` returns those entries drawn as HTML, with the images, formulas and diagrams inside, and `words.css` in the SDK gives them the look of Tisty.
- A sheet takes `row`, the entry of its type in the sidebar and in the command palette.
- `ui.setItems` takes `row` as a `kind`, for the number of that entry or to hide it. It also works with `ui.sheets` or `ui.sheets-others`.
- The `menu` of a sheet works for any type of document.
- New calls: `agents.getChanges` and `agents.resolveChange`, for the change of an agent and the words the person has not approved.
- `agents.keep` takes `theirs`, to leave the skill the agent already had, and `tisty` now writes over it.
- `agents.check` gives `hookAgents`, the agents that run hooks.
- A card says in `shows` that it draws the change that waits, and can ask for `agents.getChanges` ahead.
- `agents.createSkill` and `agents.createHook` need every detail of what they create and, if any is missing, answer `invalid`. Tisty no longer shows a form of its own.
- The `tisty` rows of `tree.show` are retired: they are accepted and show nothing.
- A card says in `reading` that its document opens to be read.
- New calls: `agents.setHeader`, to change the name and description of a skill or when a hook runs, and `card.setEditing`, to open the document of a card for writing.
- `agents.runSync` syncs the agents' files again, and `agents.setSync` pauses or resumes syncing.
- `docs.updateEntry` changes the text of one of those entries, and `docs.deleteEntry` asks the person to remove it. Both also work in the diary.
- What a plugin writes in the diary or the ideas is recorded as the person's own if they clicked or typed in its sheet right before, or if it is exactly what they wrote in the quick capture. The rule is the same for every plugin.
- The page of a sheet takes the whole place of the document, the diary too. `layout` is no longer needed, and `sheet.resize` is gone.
- `sheet.hold` is refused as `unfit` in the diary, whose days are changed one by one.

## 1.0.0

First public version of the API. It requires Tisty 1.61.0 or later.
