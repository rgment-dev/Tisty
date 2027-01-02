# What you want to do

Find here what you want your plugin to do. Each table says which call to use and which permission it asks for. To choose where the person sees it, read [What a plugin can add](what-it-can-add.md).

Each call has its own entry, with its parameters and an example, in the [API reference](api.md).

## Work with tasks

| To… | Use | Permission |
| :-- | :-- | :-- |
| Show or search tasks | `tasks.list`, `tasks.search` | `tasks.read` |
| Read a task with its steps and its page | `tasks.get` | `tasks.read`, and `docs.read` for the page |
| Read its notes and its records | `tasks.listNotes`, `tasks.listRecords` | `tasks.read` and `tasks.journal` |
| Create a task | `tasks.create` | `tasks.write` |
| Add a note to a task | `tasks.addNote` | `tasks.write` |
| Change its title, list, dates, tags or steps | `tasks.update` | `tasks.change` |
| Complete a task or open it again | `tasks.close` | `tasks.close` |

`tasks.write` only creates tasks and adds notes. To change or complete a task, ask for `tasks.change` or `tasks.close`. No call deletes tasks.

## Work with documents

| To… | Use | Permission |
| :-- | :-- | :-- |
| Show or search documents | `docs.list`, `docs.search` | `docs.read` |
| Read the text of a document | `docs.get` | `docs.read` |
| Show the entries of a document the way Tisty draws them | `docs.draw` | `docs.read` |
| Create a document | `docs.create` | `docs.add` or `docs.write` |
| Add text at the end | `docs.append` | `docs.add` or `docs.write` |
| Replace the whole text | `docs.update` | `docs.write` |
| Propose a change the person accepts or rejects | `reviews.propose`, `reviews.outcome` | `reviews.propose` |
| Move, sort or archive documents | `docs.move` | `docs.organize` |
| Change the fields or the tags | `docs.setFields` | `docs.organize` |
| Create a folder | `docs.createFolder` | `docs.organize` |
| Not lose what the person is writing | `drafts.hold`, `drafts.save` | `docs.write` |
| Know how tasks and documents are linked | `links.getNetwork`, `links.getCard` | `links.read`, and `tasks.read` or `docs.read` |

To read a reserved document, such as the diary, use `docs.private` instead of `docs.read`.

## Keep versions and go back to them

| To… | Use | Permission |
| :-- | :-- | :-- |
| Keep a version, with or without a name | `history.keep` | `history.keep` |
| Show the earlier versions | `history.list`, `history.get` | `history.read` |
| Compare two versions | `history.compare` | `history.read` |
| Go back to a version | `history.restore` | `history.restore` |

They work for a document and for a file in a folder the person chose. To go back to a version, the person sees the differences and decides.

## Connect to other services

| To… | Use | Permission |
| :-- | :-- | :-- |
| Request or send data to a site | `network.fetch` | `network.fetch` |
| Connect to an address the person types | `network.askSite` and `network.fetch` | `network.site`, or `network.local` if it is on their computer or their network |
| Use the person's account in a service | `network.signIn` and `network.fetch` | `network.signIn` |
| Use a key the plugin cannot read | A [setting](what-it-can-add.md#settings) of kind `secret` | `settings.own` and `network.fetch` |
| Share a document through your service | `share.create`, `share.check`, `share.renew` and `share.delete` | `share.provider` and `network.fetch` |

Tisty makes the `share.*` calls when the person shares: the plugin [receives them with `onAsked`](communication.md#respond-to-an-event) and answers. The sites of `network.fetch` and the [services](manifest.md#accounts) of `network.signIn` are written in the manifest. The `pull-requests` example, in [Create your first plugin](first-plugin.md#try-another-example), uses a key and works in the background.

## Work with files

| To… | Use | Permission |
| :-- | :-- | :-- |
| Save a file where the person chooses | `ui.save` | `ui.save` |
| Ask the person for a folder | `places.ask` | The one for what you will do in it: `files.read`, `mirror.in` or `mirror.out` |
| Read the files of that folder | `files.list`, `files.read` | `files.read` |
| Know that something changed in it | `places.changed` | `files.hear` and `files.read` |
| Read the files the person chooses, only once | `places.ask` with `once`, and `files.read` | `files.pick` |
| Show the files attached to a document or a task | `files.list`, `files.read` | `files.attached`, and `files.attached-content` to read what they contain |
| Keep a file inside Tisty | `files.add` | `files.add` |

`places.ask` opens a window where the person chooses. The plugin receives a name to use in the other calls, not the path.

## Keep files and documents the same

A mirror (`mirror.set`) joins documents with files in a folder chosen with `places.ask`. Tisty asks once and then carries the changes from one side to the other.

| To… | Use | Permission |
| :-- | :-- | :-- |
| Bring a file or a folder into Tisty | `mirror.set` with `way: "in"` | `mirror.in` |
| Write a document or a Tisty folder to files | `mirror.set` with `way: "out"` | `mirror.out` |
| Carry the changes both ways | `mirror.set` with `way: "both"` | `mirror.in` and `mirror.out` |
| Show how each file stands | `mirror.list` | The one of the mirror |
| Pause the mirror or end it | `mirror.pause`, `mirror.drop` | The one of the mirror |

If both sides change the same thing, the person decides. If another program obeys or runs those files, ask for `mirror.obeyed` or `mirror.runnable` instead of `mirror.out`.

## Run programs and use the computer

| To… | Use | Permission |
| :-- | :-- | :-- |
| Run a script once | `processes.run` | `processes.run` |
| Approve a script for another program to run | `processes.keep` | `processes.keep` |
| Know whether a program is installed | `device.findPrograms` | `device.programs` |
| Record sound or take a photo | `device.record` | `device.record` |

The person reads each script before approving it.

## Keep up to date and notify

| To… | Use | Permission |
| :-- | :-- | :-- |
| Know that something changed | `events.changed` | `events.hear` |
| Receive a list again when it changes | `live.watch`, `live.changed` | The one of the call you follow, such as `tasks.read` |
| Do something at a set time | `clock.set`, `clock.rang` | `clock.own` |
| Keep the plugin's data on this computer | `store.set`, `store.get` | `store.own` |
| Take that data to the person's other computers | `store.set` with `synced` | `store.synced` |
| Read the settings the person chose | `settings.get` | `settings.own` |
| Show a system notice | `notices.show` | `notices.show` |
| Open a task or a document | `ui.open` | `ui.open` |
| Copy something to the clipboard | `ui.copy` | `ui.copy` |

Tisty makes the calls `events.changed`, `places.changed`, `live.changed` and `clock.rang`, and the plugin receives them with `onAsked`.

## If you cannot find it

These tables gather the most common uses, not everything that can be done. Check the [full reference](api.md). If something your plugin needs is missing, [tell us what you want to achieve](https://github.com/rgment-dev/Tisty/issues/new/choose).
