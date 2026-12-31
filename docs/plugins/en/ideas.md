# Ideas to start

The API is made of loose pieces. Each one does one thing, has its own permission and works without the others, so you can combine them into something nobody thought of. These ideas show how they fit together. They are not a list of what can be done.

Several of these calls belong to API 1.1 and need Tisty 1.62. The [reference](api.md) says since which version each one exists, and [Keep the plugin up to date](updates.md#move-from-the-api-10-to-the-11), how to move a plugin from 1.0.

## With the code in sight

Each sample is a whole plugin, with its tests. It asks only for the permissions it uses and keeps working if the person takes an optional one back.

| Sample | Main pieces |
| :-- | :-- |
| [Task board](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/task-board) | `watch("tasks.list")` → `tasks.update` → `tasks.close` |
| [Calendar](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/calendar) | `watch("tasks.list")` → `tasks.update` → `clock.set` → `notices.show` |
| [Recipe book](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/recipe-book) | `docs.create` → `drafts.*` → `history.list` → `tasks.create` |
| [Voice notes](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/voice-notes) | `places.ask` → `files.add` → `drafts.save` |
| [Folder mirror](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/folder-mirror) | `places.ask` → `mirror.set` → `watch("mirror.list")` |
| [Conversation log](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/conversation-log) | `places.ask` → `mirror.set` → `mirror.shape` |
| [Chat with an agent](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/agent-chat) | `talks.open` → `watch("talks.get")` → `talks.fill` |
| [Ask an agent](https://github.com/rgment-dev/Tisty/tree/main/samples/plugins/ask-agent) | `talks.open` → `texts.draw` → `docs.create` |

The two that talk with an agent need `talks.*`, which is [turned on apart](what-you-want-to-do.md#talk-with-an-agent).

## To imagine

| Idea | Main pieces |
| :-- | :-- |
| Note bridge: [edit your documents in another app](what-you-want-to-do.md#edit-your-documents-in-another-app) | `mirror.set` with `way: "both"` → `reviews.open` |
| Two versions, side by side | `history.list` → `history.compare` → `history.restore` |
| Rules for another agent, in the folder it reads | `docs.create` → `mirror.set` |
| Habits and streaks | `tasks.close` → `activity.get` → `clock.set` |
| Photo album | `files.list` → `files.read` → `files.add` |
| Highlights of your books | `places.ask` → `files.read` → `reviews.propose` |
| My blog | `share.create` → `network.fetch` |
| Focus: a task and a clock | `tasks.get` → `clock.set` → `notices.show` |
| Writing goals | `activity.get` → `store.set` |

## From the idea to the plugin

1. Write in one sentence what the person will see.
2. Look up each part in [What you want to do](what-you-want-to-do.md) and note the call and its permission.
3. Decide which permissions are required. The rest are optional.
4. [Create the plugin](first-plugin.md) with the first part and add the others one by one.

If you find yourself writing code to compare files, join two texts, read again every so often or make backups, look for the piece: that work is Tisty's.
