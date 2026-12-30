# API changes

## 1.1.0

It requires Tisty 1.62.0 or later, which for now is a candidate: [how to try it](updates.md#try-the-api-11). A plugin written for the API 1.0 keeps working with no change.

### New

- **Hear what changes.** `live.watch` reads something once and tells the plugin each time it changes. The SDK offers it as [`watch`](sdk.md#livets).
- **Change and complete tasks,** with a permission for each.
- **Files and folders the person chooses,** to read them, keep them inside Tisty or sync them with documents in one direction or both.
- **History** of a document or a file, to keep versions, compare them and restore them.
- **Proposals** that write nothing until the person decides.
- **Drafts** kept by Tisty while the person writes.
- **Alarms,** to wake the plugin at a time.
- **Conversations with an agent.** The person approves each message before it is sent.

### Replaced

What is on the left keeps working in every version 1 of Tisty and will not exist in the 2. `npm run check` points out what your plugin uses.

<!-- reference:replaced -->

The tables are shown in the [web guide](https://plugins.tisty.app/changes), and are generated from [`rules.json`](https://github.com/rgment-dev/Tisty/blob/main/npm/create-plugin/template/sdk/rules.json). In the repository, see `deprecated` in that file.

## 1.0.0

First public version of the API. It requires Tisty 1.61.0 or later.
