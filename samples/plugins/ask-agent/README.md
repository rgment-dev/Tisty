# Ask an agent

A plugin for [Tisty](https://www.tisty.app/) that asks one of your agents
something and keeps the answer as a document, if you want.

It is as small as talking with an agent gets, and each thing it does is a piece
apart that knows nothing of the others: one talks, one draws and one keeps.
[Agent chat](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/agent-chat) shows the rest of a conversation: its steps, its
plan, its options and what it is about.

Write your question and choose the agent. The question waits in Tisty's own field
until you send it, and what the agent asks you, you answer to Tisty.

## How it works

| File | What it does | What it needs |
| :-- | :-- | :-- |
| `src/api/agents.ts` | `talks.open` with no agent, so you choose; `talks.fill`, and `talks.get` heard with `watch` | `talks.open` |
| `src/api/texts.ts` | `texts.draw` shows any Markdown as a document would | Nothing |
| `src/api/texts.ts` | `texts.openLink` opens a link of it | `ui.open` |
| `src/api/docs.ts` | `docs.create` keeps the answer | `docs.add` |

Take away the last two permissions and it still asks and shows. Take one of these
files to your plugin and it works there without the rest: `texts.draw` draws the
answer of a server, or a file, as well as that of an agent.

Tisty lets a plugin talk with agents only once it has been reviewed, or while you
are making it, if you turn it on in Settings.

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
