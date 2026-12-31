# What you want to do

Find here what you want your plugin to do. Each table says which call to use and which permission it asks for, and you can combine them as you like. To choose where the person sees it, read [What a plugin can add](what-it-can-add.md).

Each call has its own entry, with its parameters and an example, in the [API reference](api.md).

Several of these calls belong to API 1.1 and need Tisty 1.62. The [reference](api.md) says since which version each one exists, and [Keep the plugin up to date](updates.md#move-from-the-api-10-to-the-11), how to move a plugin from 1.0.

## Work with tasks

| To… | Use | Permission |
| :-- | :-- | :-- |
| Show or search tasks | `tasks.list`, `tasks.search` | `tasks.read` |
| Read a task with its steps and its page | `tasks.get` | `tasks.read`, and `docs.read` for the page |
| Read its notes and its records | `tasks.listNotes`, `tasks.listRecords` | `tasks.read` and `tasks.journal` |
| Create a task or add a note to it | `tasks.create`, `tasks.addNote` | `tasks.write`, and `notices.show` for a reminder |
| Change its title, list, days, tags or steps | `tasks.update` | `tasks.change` |
| Complete it or open it again | `tasks.close` | `tasks.close` |

These are three separate permissions: `tasks.write` does not change or complete the tasks that already exist. Ask only for the one you use.

With `every`, `tasks.list` and `tasks.search` filter by list, tags, priority and dates.

## Work with documents

| To… | Use | Permission |
| :-- | :-- | :-- |
| Show or search documents | `docs.list`, `docs.search` | `docs.read` |
| Read the text of a document | `docs.get` | `docs.read` |
| Show the entries of a document as Tisty shows them | `docs.listEntries` and `docs.draw` | `docs.read` |
| Show any Markdown text as a document would look | `texts.draw` | None |
| Create a document or add text at the end | `docs.create`, `docs.append` | `docs.add` |
| Add an entry, under a day or a heading | `docs.addEntry`, with `kind` for a type or `doc` for a document | `docs.add` |
| Change an entry, or move it | `docs.updateEntry`, `docs.moveEntry` | `docs.write` |
| Take entries out, with a way to undo it, or ask the person first | `docs.removeEntries`, `docs.deleteEntry` | `docs.write` |
| Replace the whole text | `docs.update` | `docs.write` |
| Keep what the person writes until they save it | `draftFor`, from `sdk/draft.ts` | `docs.add` or `docs.write` |
| Change its fields and tags, move it or create a folder | `docs.setFields`, `docs.move`, `docs.createFolder` | `docs.organize` |
| Know how tasks and documents are linked | `links.getNetwork`, `links.getCard` | `links.read`, and `tasks.read` or `docs.read` |

`docs.write` includes what `docs.add` allows. To read a private document, such as the diary, use `docs.private` instead of `docs.read`.

## Go back and propose changes

| To… | Use | Permission |
| :-- | :-- | :-- |
| Keep a version, with a name or without one | `history.keep` | `history.keep` |
| Show and read earlier versions | `history.list`, `history.get` | `history.read` |
| Compare two versions, documents or files | `history.compare` | The one that allows reading each of them |
| Go back to a version | `history.restore` | `history.restore` |
| Propose a change without writing it | `reviews.propose` | `reviews.propose` |
| Know how what the plugin proposed ended | `reviews.outcome` | `reviews.propose` |
| Show what waits for the person | `reviews.list`, `reviews.open` | `reviews.read` |

The person sees the changes and decides. What is already decided no longer appears in `reviews.list`. Of what it proposed, the plugin can know whether it was accepted, never what the person saw or wrote.

`history.*` also works for a file of a place: Tisty keeps a version each time it writes over it.

## Work with files and folders

| To… | Use | Permission |
| :-- | :-- | :-- |
| Read once the file the person chooses | `places.ask` with `once`, and `files.read` | `files.pick` |
| Read a folder the person chooses | `places.ask`, `files.list` and `files.read` | `files.read` |
| Know that something changed in that folder | Answer `places.changed` | `files.hear` and `files.read` |
| Keep a file inside Tisty | `files.add` | `files.add` |
| Save a file where the person chooses | `ui.save` | `ui.save` |
| Take a line out of the settings of another program, and be able to give it back | `files.setAside`, `files.listAside` and `files.putBack` | `mirror.obeyed` or `mirror.runnable` |
| Bring files into Tisty and keep them up to date | `mirror.set` with `way: "in"` | `mirror.in` |
| Write documents in a folder and keep them up to date | `mirror.set` with `way: "out"` | `mirror.out` |
| Bring a format Tisty does not know | `mirror.set` with `shaped`, and answer `mirror.shape` | `mirror.in` |
| Record sound or take a photo | `device.record` | `device.record` |

`files.read` gives the file in the form you ask for: text, Markdown, a table or calendar events. The person chooses each folder, and the plugin never knows where it is. `places.changed` tells that something changed, not what: read the folder again.

`ui.save` saves text, or any other file in base64 with `bytes`: images or `.zip`, among others. Tisty refuses those that could run something. For an Excel workbook, send the sheets and the cells in `table`, and Tisty writes the `.xlsx`.

With `device.record`, Tisty opens its own window and the person records, stops and accepts. The plugin gets the file only if the person accepts it, and nothing uses it until you put it in a document or a task.

A mirror (`mirror.*`) watches both sides for you: there is no need to read the folder every so often or to compare files. It goes one way or both, and it requires neither versions nor any other permission, unless you choose the documents by their type, their tags or their fields, which needs `docs.read`.

The name of a file may say what is in a document. That is why `mirror.list` gives it only to a plugin with `docs.read`: ask for it as optional, and without it show how many documents there are. In each card, the `to` of its `ends` then has `place` and no `file`.

What comes in as a document can hold up to 500 KB. A longer file waits, so when you answer `mirror.shape` leave out what the person does not need to read.

### Bring a folder into Tisty

This mirror turns each file with text in a folder into a document, and then brings what changes in it. It only needs `mirror.in`:

```ts
await call("mirror.set", {
  mirrors: [{ mirror: "texts", from: { things: [{ place }] }, way: "in" }],
});
```

`place` is what `places.ask` gave you with `uses: ["in"]`. As there is no `to`, the person chooses in the same question the folder of Tisty where the documents go, and the plugin does not know which one it is. To bring only a part, add `file` beside `place`: a folder of that place or one file.

- It never writes in the folder they come from. If a file is deleted, its document stays.
- Markdown and plain text come as they are. Any other file with text, as a table or a script, comes as a block of code.
- It brings up to 2,000 files from each folder. The passwords and keys Tisty recognizes come covered.
- If the person changed the document in Tisty and the file changes too, Tisty does not write over it: it waits.
- In `mirror.list`, a file that is not a document yet has `of: null`.

### Edit your documents in another app

This mirror keeps each document of a folder of Tisty as a file, and brings back what changes in that file:

```ts
await call("mirror.set", {
  mirrors: [
    {
      mirror: "notes",
      from: { every: { folder } },
      to: [{ place, path: "{title}.md" }],
      way: "both",
    },
  ],
});
```

`folder` is the id of the folder of Tisty: the value `settings.get` gives for a [setting](what-it-can-add.md#settings) of kind `folder`. `place` is what `places.ask` gave you with `uses: ["in", "out"]`. The name in `mirror` is yours: calling again with the same one changes that mirror.

- It follows the documents that are already in Tisty and those that come to that folder. A file with no document does not come in: [Bring a folder into Tisty](#bring-a-folder-into-tisty) is for that.
- If the file was already there and says something else, or both sides changed, Tisty waits until the person chooses.
- `mirror.list` gives one card for each document. A mirror with nothing in it gives a single card, with `of: null` and no `ends`. If you have none, the list is empty.
- Show `said` as it comes: it says how each one stands, in the person's language. Offer only what `may` allows.
- If `may` includes `place`, call `places.ask` with that `place`, the same `kind` and `uses`, and without `suggest`, and the person chooses it again.
- `mirror.pause` pauses the mirror on this computer, or goes on with it with `paused: false`. Each card says in `paused` who paused it: offer to go on only if it was the plugin. What the person paused, only they let go on.
- If the person takes back the permission of one way, the other goes on. In `ends`, `stopped` says which one stopped.

## Talk with an agent

| To… | Use | Permission |
| :-- | :-- | :-- |
| Open a conversation, also about a document or a task | `talks.open`, with `of` | `talks.open` |
| Show what is said | `watch("talks.get", …)` | `talks.open` |
| Write in the person's field, who decides whether to send it | `talks.fill` | `talks.open` |
| Send a message the person does not review | `talks.send` | `talks.send` |
| Save the conversation in a document that follows it | `mirror.set` with `way: "in"` | `mirror.in` |
| Save only an answer | `docs.create` | `docs.add` |

With `of`, the plugin only says which document or task it is about. Tisty prepares what the agent gets. If you name no agent, the person chooses one of theirs.

`talks.*` is turned on apart from the rest of the API 1.1. In a Tisty without it, a plugin that asks for `talks.open` cannot be installed.

Only a plugin Tisty reviewed can talk with an agent. To try yours while you make it, turn it on in **Settings**.

If the plugin also sends data out of Tisty, it needs `sends.confirmed` as well: the person sees and authorizes each thing it sends.

## Connect to other services

| To… | Use | Permission |
| :-- | :-- | :-- |
| Get data from a site in the manifest, or send it | `network.fetch` | `network.fetch` |
| Connect to an address the person writes | `network.askSite` and `network.fetch` | `network.site`, or `network.local` on their computer or their network |
| Sign in to the person's account | `network.signIn` | `network.signIn` |
| Use a key without the plugin reading it | A [setting](what-it-can-add.md#settings) of kind `secret` | `settings.own` and `network.fetch` |
| Share a document through your service | `share.create`, `share.check`, `share.renew` and `share.delete` | `share.provider` and `network.fetch` |

`network.fetch` waits 8 seconds and gives text. For the rest:

- Send an image or any other file with `bytes`, in base64, in place of `body`. With `file` you send one of a place or kept in Tisty, and with `parts`, a form with files.
- Get the answer with `form`, and it comes in `content`: `"bytes"` for a file, `"text"` or `"markdown"` for a long text, `"events"` for a calendar and `"data"` for JSON, TOML or XML.
- If `next` is not `null`, a part is missing: ask for it with `after`, beside the same `url` and, if you used one, the same account or secret. Tisty keeps the answer for five minutes and does not ask the site again.
- If the site takes long, use `waitSeconds`, up to 600.

Tisty makes the `share.*` calls when the person shares: the plugin [receives them with `onAsked`](communication.md#respond-to-an-event) and answers them.

## Stay up to date and notify

| To… | Use | Permission |
| :-- | :-- | :-- |
| Show something that updates by itself | `watch`, from `sdk/live.ts` | The one of the call that reads it |
| Start at a time, or every so often | `clock.set`, `clock.list`, and answer `clock.rang` | `clock.own` |
| Show a system notice | `notices.show` | `notices.show` |
| Know how much something was used or changed | `activity.get` | `activity.read` |
| Keep data of the plugin on this computer | `store.set`, `store.get` | `store.own` |
| Take it to the person's other computers | `store.set` with `sync: true` | `store.synced` |
| Keep it on a task, a document or a folder, and read it all at once | `store.set` with `of`, and `store.getAll` | `store.own` or `store.synced` |
| Read the settings the person chose | `settings.get` | `settings.own` |
| Open a task or a document | `ui.open` | `ui.open` |
| Copy something to the clipboard | `ui.copy` | `ui.copy` |

`activity.get` answers, day by day, how many times each document, task or script of the plugin changed, and how many it was read or run. It also says who did it. What Tisty does not know comes as `null`, never as zero. Reads and runs are kept for 30 days, and are only those of this computer.

## Run a script

| To… | Use | Permission |
| :-- | :-- | :-- |
| Run it once, with input, output and a folder to work in | `processes.run` with `input`, `output` and `place` | `processes.run` |
| Approve it so another program runs it | `processes.keep` | `processes.keep` |
| See the approved ones or take one back | `processes.list`, `processes.drop` | `processes.keep` |

The person reads the whole script before accepting.

## If you cannot find it

These tables gather the most common uses, not everything that can be done. [Ideas to start](ideas.md) has examples of how they are combined. Check the [full reference](api.md). If something your plugin needs is missing, [tell us what you want to achieve](https://github.com/rgment-dev/Tisty/issues/new/choose).
