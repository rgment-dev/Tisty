# What you want to do

Find here what you want your plugin to do. Each table says which call to use and which permission it asks for, and you can combine them as you like. To choose where the person sees it, read [What a plugin can add](what-it-can-add.md).

Each call has its own entry, with its parameters and an example, in the [API reference](api.md).

## Work with tasks

| To… | Use | Permission |
| :-- | :-- | :-- |
| Show or search tasks | `tasks.list`, `tasks.search` | `tasks.read` |
| Read a task with its steps and its page | `tasks.get` | `tasks.read`, and `docs.read` for the page |
| Read its notes and its records | `tasks.listNotes`, `tasks.listRecords` | `tasks.read` and `tasks.journal` |
| Create a task | `tasks.create` | `tasks.write` |
| Add a note to a task | `tasks.addNote` | `tasks.write` |

`tasks.write` creates tasks and adds notes. It does not allow the plugin to change, complete or delete the ones that already exist.

## Work with documents

| To… | Use | Permission |
| :-- | :-- | :-- |
| Show or search documents | `docs.list`, `docs.search` | `docs.read` |
| Read the text of a document | `docs.get` | `docs.read` |
| Show the entries of a document the way Tisty draws them | `docs.draw` | `docs.read` |
| Create a document | `docs.create` | `docs.write` |
| Add text at the end | `docs.append` | `docs.write` |
| Replace the whole text | `docs.update` | `docs.write` |
| Know how tasks and documents are linked | `links.getNetwork`, `links.getCard` | `links.read`, and `tasks.read` or `docs.read` |

To read a reserved document, such as the diary, use `docs.private` instead of `docs.read`.

## Connect to other services

| To… | Use | Permission |
| :-- | :-- | :-- |
| Request or send data to a site | `network.fetch` | `network.fetch` |
| Use a key the plugin cannot read | A [setting](what-it-can-add.md#settings) of kind `secret` | `settings.own` and `network.fetch` |
| Share a document through your service | `share.create`, `share.check`, `share.renew` and `share.delete` | `share.provider` and `network.fetch` |

Tisty makes the `share.*` calls when the person shares: the plugin [receives them with `onAsked`](communication.md#respond-to-an-event) and answers. The sites are written in the manifest. The `pull-requests` example, in [Create your first plugin](first-plugin.md#try-another-example), uses a key and works in the background.

## Work with files and programs

| To… | Use | Permission |
| :-- | :-- | :-- |
| Save a file where the person chooses | `ui.save` | `ui.save` |
| Read files the person approved | `linked.ask`, `linked.list` and `linked.get` | `linked.read` |
| Write documents to files outside Tisty | `linked.ask` and `linked.propose` | `linked.write` and `docs.read` |
| Run a script | `processes.run` | `processes.run` |

The paths the plugin may ask for are written in `linked`, inside the [manifest](manifest.md). The person approves each change to a file and each script.

## Keep up to date and notify

| To… | Use | Permission |
| :-- | :-- | :-- |
| Know that something changed | `events.changed` | `events.hear` |
| Keep the plugin's data on this computer | `store.set`, `store.get` | `store.own` |
| Read the settings the person chose | `settings.get` | `settings.own` |
| Show a system notice | `notices.show` | `notices.show` |
| Open a task or a document | `ui.open` | `ui.open` |
| Copy something to the clipboard | `ui.copy` | `ui.copy` |

Tisty also makes the `events.changed` call, and the plugin receives it with `onAsked`.

## If you cannot find it

These tables gather the most common uses, not everything that can be done. Check the [full reference](api.md). If something your plugin needs is missing, [tell us what you want to achieve](https://github.com/rgment-dev/Tisty/issues/new/choose).
