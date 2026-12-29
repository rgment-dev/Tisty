# Agent chat

A plugin for [Tisty](https://www.tisty.app/) that talks with the agents you
connected, in a view of its own.

Start a conversation, choose the agent, and write in Tisty's field. The view
shows what the agent says, what it does and its plan, as it goes. You can quote
an answer, change what the agent lets you choose, stop it, close the
conversation, or go on with it in the terminal.

You can save it as a document too: Tisty asks for the folder, and adds what is
said later. The plugin asks for no document of yours and never learns the folder.
Take that permission away and it still talks: only saving stops.

The plugin sends no message by itself, and never answers the agent for you.

## How it works

| File | What it shows |
| :-- | :-- |
| `manifest.json` | The two permissions it needs, and the one it can do without |
| `src/api/live.ts` | `live.watch` and `live.changed`: read once, and hear each change |
| `src/api/talks.ts` | The calls of a conversation |
| `src/api/saving.ts` | `mirror.set` with no destination: the person chooses it |
| `src/core/joined.ts` | A piece that comes again takes the place of the one before |
| `src/ui/piece.ts` | Each kind of piece, and nothing for one it does not know |

## Develop

Requires [Node.js](https://nodejs.org) 22.18 or later, and Edge or Chrome for the
tests.

```sh
npm install
npm run build    # builds the plugin in package/
npm run check    # runs the tests and every check of the directory
```

## Licence

[MIT](LICENSE), `sdk/` included.
