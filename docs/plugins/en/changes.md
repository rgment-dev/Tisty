# API changes

## 1.1.0

It requires Tisty 1.61.0 or later. A plugin created for 1.0.0 works without changes.

- The manifest takes `icon`, the icon of the plugin.
- A section of a tree and a document sent with `tree.show` can carry an `icon`.
- New icons: `wand`, `hook`, `list-check`, `brain` and `shapes`.
- `ui.open` takes `history`, which opens the earlier versions of a document.
- `docs.openLink` opens a link of a document, right after the person presses.
- `docs.listEntries` returns a document by its entries: the days of a diary, the notes of the ideas sheet or the sections of any other.
- New calls: `agents.listDrafts` and `agents.resolveDraft`, for what the agents proposed and the person has not answered.
- `docs.draw` returns those entries drawn as HTML, with the images, formulas and diagrams inside, and `words.css` in the SDK gives them the look of Tisty.

## 1.0.0

First public version of the API. It requires Tisty 1.61.0 or later.
