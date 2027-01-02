# Conversation log

A plugin for [Tisty](https://www.tisty.app/) that brings the conversations
another program saves, each one as a document you can read, search and link.

It reads files that end in `.jsonl`, with one message on each line:

```json
{ "role": "user", "text": "What is left for the trip?" }
{ "role": "assistant", "text": "The tickets." }
```

Choose the folder where they are, and where in Tisty they go. A conversation
that goes on grows in its document too. Nothing is written in that folder, and
the plugin connects to nothing.

Only what the person and the assistant say comes. A document holds 500 KB, so a
conversation longer than that waits and does not come.

The name of a file may say what is in it, so showing the names asks to read
documents. Without that permission they still come, and the view only counts
them.

## How it works

Tisty watches the folder, reads the files, cuts the long ones, hides the keys it
finds and keeps the documents. The plugin only says how a piece of a file reads
as Markdown.

| File | What it shows |
| :-- | :-- |
| `src/core/messages.ts` | The format: a piece of a file in, Markdown out, with nothing kept. For another format, change this file alone |
| `src/index.ts` | `mirror.shape`, which Tisty asks with no view open |
| `src/api/log.ts` | `mirror.set` with `shaped` and `cut`, one way in |

## Develop

Requires [Node.js](https://nodejs.org) 22.18 or later, and Edge or Chrome for
the tests.

```sh
npm install
npm run build    # builds the plugin in package/
npm run check    # tests and checks; the directory looks at more when you send it
```

## Licence

[MIT](LICENSE), `sdk/` included.
