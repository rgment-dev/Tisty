# API changes

## 1.1.0

It requires Tisty 1.62.0 or later, which for now is a candidate: [how to try it](updates.md#try-the-api-11). A plugin written for the API 1.0 keeps working with no change.

### New

- **Hear what changes:** `live.*` reads something once and tells the plugin each time it changes. The SDK offers it as [`watch`](sdk.md#livets).
- **Tasks and documents:** `tasks.update`, `tasks.close`, `docs.setFields`, `docs.move` and `docs.createFolder`.
- **Drafts:** `drafts.*`, kept by Tisty while the person writes.
- **Entries by their id:** `docs.addEntry` and `docs.moveEntry` in any document, and `docs.removeEntries`.
- **Folders and files the person chooses:** `places.*`, `files.*` and `mirror.*`, one way or both.
- **Versions and proposals:** `history.*` and `reviews.*`. A proposal writes nothing until the person decides.
- **Data of the plugin:** `store.*` can keep it on a task, a document or a folder with `of`, and take it to the person's other computers with `sync`.
- **Talking with an agent:** `talks.*`, turned on apart from the rest.
- **Alarms:** `clock.*`, to wake the plugin at a time.
- **Calls of the 1.0 that grow:** `network.fetch` sends and gets files and forms, `ui.save` saves more types and Excel workbooks, `processes.run` takes input, output and a folder, and `tasks.list` and `links.getNetwork`, filters.
- **And also:** `texts.draw`, `activity.get`, `device.record`, `network.askSite`, `network.signIn` and `processes.keep`.

### Replaced

What is on the left keeps working in every version 1 of Tisty and will not exist in the 2. `npm run check` points out what your plugin uses, and [Move from the API 1.0 to the 1.1](updates.md#move-from-the-api-10-to-the-11) says how to change it.

<!-- reference:replaced -->

The tables are shown in the [web guide](https://plugins.tisty.app/changes), and are generated from [`rules.json`](https://github.com/rgment-dev/Tisty/blob/main/npm/create-plugin/template/sdk/rules.json). In the repository, see `deprecated` in that file.

## 1.0.0

First public version of the API. It requires Tisty 1.61.0 or later.
