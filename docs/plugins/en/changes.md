# API changes

## 1.1.0

It requires Tisty 1.62.0 or later. A plugin for 1.0 keeps working unchanged.

- **Folders and files:** `places.*`, `files.*` and `mirror.*`, one way or both.
- **Versions and proposals:** `history.*` and `reviews.*`, on any document.
- **Talking with an agent:** `talks.*`, turned on apart from the rest.
- **Updating by itself:** `live.*`, with `watch` in the SDK.
- **Tasks and documents:** `tasks.update`, `tasks.close`, `docs.setFields`, `docs.move`, `docs.createFolder` and `drafts.*`.
- **Data of the plugin:** `store.*` can keep it on a task, a document or a folder with `of`, and take it to the person's other computers with `sync`.
- **And also:** `texts.draw`, `clock.*`, `activity.get`, `device.record`, `network.askSite`, `network.signIn` and `processes.keep`.

`agents.*`, `linked.*` and other calls have a replacement. [Move from 1.0 to 1.1](updates.md#move-from-10-to-11) says which one.

## 1.0.0

First public version of the API. It requires Tisty 1.61.0 or later.
