# API changes

## 1.1.0

It requires Tisty 1.61.0 or later. A plugin created for 1.0.0 works without changes, except one that shows a document under `layout` `days` or uses `sheet.resize`.

- The manifest takes `icon`, the icon of the plugin.
- A section of a tree and a document sent with `tree.show` can carry an `icon`.
- New icons: `wand`, `hook`, `list-check`, `brain` and `shapes`.
- `ui.open` takes `history`, which opens the earlier versions of a document.
- `docs.openLink` opens a link of a document, right after the person presses.
- `docs.listEntries` returns a document by its entries: the days of a diary, the notes of the ideas sheet or the sections of any other.
- New calls: `agents.listDrafts` and `agents.resolveDraft`, for what the agents proposed and the person has not answered.
- `docs.draw` returns those entries drawn as HTML, with the images, formulas and diagrams inside, and `words.css` in the SDK gives them the look of Tisty.
- `docs.updateEntry` changes the text of one of those entries, and `docs.deleteEntry` asks the person to remove it. Both also work in the diary.
- What a plugin writes in the diary or the ideas is recorded as the person's own if they clicked or typed in its sheet right before, or if it is exactly what they wrote in the quick capture. The rule is the same for every plugin.
- The page of a sheet takes the whole place of the document, the diary too. `layout` is no longer needed, and `sheet.resize` is gone.
- `sheet.hold` is refused as `unfit` in the diary, whose days are changed one by one.

## 1.0.0

First public version of the API. It requires Tisty 1.61.0 or later.
