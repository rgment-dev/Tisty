# Agent chat

A plugin for [Tisty](https://www.tisty.app/) that talks with the agents you
connected, in a view of its own.

Choose **Talk with an agent about it** in the menu of a document or a task, and
the conversation opens beside it. The plugin only tells Tisty which one it is:
what the agent gets of it, its references and what Tisty remembers, is put
together and sent by Tisty. You can talk about nothing in particular too.

Start a conversation, choose the agent, and write in Tisty's field. The view
shows what the agent says, what it does and its plan, as it goes. You can quote
an answer, change what the agent lets you choose, stop it, close the
conversation, or go on with it in the terminal.

You can save it as a document too: Tisty asks for the folder, and adds what is
said later. The plugin asks for no document of yours and never learns the folder.
Take that permission away and it still talks: only saving stops. Without those to
read documents and tasks, it talks without knowing which one you have open.

The plugin sends no message by itself, and never answers the agent for you.

## How it works

| File | What it shows |
| :-- | :-- |
| `manifest.json` | The two permissions it needs, and those it can do without |
| `src/handlers/talk.ts` | `talks.open` with `of`, from the menu, and the view beside |
| `src/view.ts` | `watch`, of `sdk/live.ts`: read once, and hear each change |
| `src/api/talks.ts` | The calls of a conversation |
| `src/api/saving.ts` | `mirror.set` with no destination: the person chooses it |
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
