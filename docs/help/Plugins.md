# Plugins

A plugin adds a feature to Tisty, such as the diary or the Brainsty map.
Tisty comes with five, already on. You don't have to do anything to use them.
If one is no use to you, remove it. Your tasks and documents stay as they are.

## The five Tisty comes with

| Plugin | What it is for | More |
| :-- | :-- | :-- |
| **Diary** | Writing what happened each day, with short notes stuck to it | [Diary](Documents#diary) |
| **Ideas** | Keeping loose ideas on one sheet, until one becomes a task or goes into a document | [Ideas](Documents#ideas) |
| **Brainsty** | Seeing on a map how your tasks and documents link to each other | [The Brainsty network](Brainsty-Network) |
| **Diagrams** | Drawing the diagrams in your documents and editing them in their window | [Diagrams](Diagrams) |
| **Agents** | Arranging the rules, skills and hooks of your AI assistants | [Agents](AGENTS-Folder) |

Your tasks, your documents, sync and your agent's connection are not plugins: they are always there.

## Remove one of Tisty's, or install it again

**Settings › Plugins** has two parts: **From the community** on top and **Official** below, with a card for each of the five. The blue seal beside a name says Tisty made it.

The official ones have no switch: if you do not use one, you remove it.

- **Remove it**: open the **«…»** menu of its card and choose **Remove**. Its files, its permissions and what it saved on this computer are deleted. If it saved something for your other computers, Tisty asks whether to delete it there too. It does not come back by itself when you update Tisty.
- **Install it again**: its card stays among the official ones, dimmed. Press **Install**. It needs no internet. Tisty shows you what it needs and, apart, what is optional, unmarked: mark what you want to give it and confirm with **Install**.
- **If you had one turned off** in an earlier version, it stays off on this computer. Press **Turn on** on its card and it comes back as you left it, with no restart. After that it is not turned off again.

## Install other plugins

**Explore plugins**, in **Settings › Plugins**, opens Tisty's directory.

1. Press **Update the directory** to bring the list. It is downloaded only when you press that button.
2. Search by name, keyword or author, and open one to see what it does and what it asks for.
3. Press **Choose permissions**, look them over and confirm the installation.

The directory shows only Tisty's own until you turn on **Allow community plugins**, in **Settings › Plugins**. It is off by default.

Community plugins are made by other people. The ones in the directory passed an automatic review and are signed, so nobody can change them on the way. They can still have faults: install one only if you trust its author. Each one you install has its card under **From the community**, with its own switch: turned off, it stays off even if you close Tisty or update it. If you turn off **Allow community plugins**, they all stop and do not open until you turn it on.

With the switch on you can also install one that is not in the directory, with **Install from a file…**. Tisty did not review it.

Do you want to make one? Start with the [developer guide](https://plugins.tisty.app/). With the switch on, **Read the guide** opens it from that page.

The last step of the welcome invites you too: **Create your own** opens the guide, and **Explore plugins** opens the directory, turning on and installing nothing by itself. The ones other people make will appear in the directory over time.

## What happens to your things when you remove one

Your tasks and documents stay as they are. This is what changes:

- **Your diary and your ideas** stay in your Library. They open and are edited like any Markdown document, and the quick capture no longer offers that mode.
- **Your diagrams** show as a code block inside the document. When you install **Diagrams** again, the drawing comes back.
- **The links** between your tasks and documents go on working. Without **Brainsty** only the map is gone.
- **Your rules, skills and hooks** stay in their folder and open like any document, without their card or the sync buttons. Tisty stops writing in your assistants' files, which stay as they were. Your assistants' connection to Tisty does not change. Nor can they propose changes in that folder; what they had already proposed you can approve or discard.

What is lost is what the plugin kept apart, such as what you wrote in the **Diary** and have not sent yet. If a plugin held text you had not saved to a document, it waits in **Settings › Plugins**, under **Texts from plugins you removed**, until you delete it.

> [!NOTE]
> Removing **Agents** does not take out your hooks: your assistants go on running them. To stop one, first use [**Take it out of the agents**](Hooks-and-Skills#register) on its page.
>
> When you install **Agents** again, Tisty goes back to writing where it left off. If you changed a file by hand in the meantime, it does not replace it without asking you.

## Permissions

A permission says what a plugin can do, such as reading your documents or making a task. Tisty checks it every time.

Tisty's five come with all their permissions already given. If you remove one and install it again, you choose the optional ones anew.
None of the five asks to connect to the internet.

**To see them or take them back**

1. In **Settings › Plugins**, open the **«…»** menu of its card and choose **Configure**.
2. Under **Permissions given** is each one, with its reason and a switch.
3. Turn off the one you want to take back. It counts from that moment.

- The ones marked **Needed** it cannot work without. If you take one back, the plugin is **Paused** until you give it back in that same window, under **It needs**.
- The others are optional: without them it works all the same, with a little less. The ones you have not given are under **You can also give it**.
- The **Delicate** ones are not given at install. Read what may happen before you turn one on.

If a plugin needs one you have not given, Tisty tells you and takes you to its settings.

**What it asks you as you use it**

- **Folders and files**: you choose which ones. A folder holds until you take it back; a file it opens once is asked for each time.
- **Scripts other programs may run**: you read each one whole and approve it once. If it changes, Tisty asks again.
- **Changes it proposes**: they wait in the document, or in the folder where a new one would go. You see what changes and accept or discard it there.

The folders and scripts are in that same **Configure** window, to take back when you want. Turning a community plugin off does not stop its scripts by itself: Tisty asks whether to stop them too.

**If a new version asks for new permissions**

If it cannot work without one of them, its card says **Paused** and the plugin does not open until you answer.
Meanwhile, Tisty does the same without it.
Press **See what it asks for**, on that card: you see what is new first and, below, the permissions it already has. Mark the optional ones you want to give it and press **Update**.
If all that is new is optional, it does not pause: it comes turned off, and you are asked when the plugin needs it.
If the new version only stops asking for something, Tisty does not ask you.
It does not ask either the first time an installer brings one of Tisty's five that you already had: what is new comes given, only that once, and what you had turned off stays off.

## If one stops

If a plugin stops answering, Tisty turns it off and goes on working without it.

- Its card says **Stopped** · «It stopped answering and Tisty turned it off.».
- If you had it in front of you, a notice at the bottom right tells you, for example **Brainsty closed**.
- To open it again, press **Turn on again**, on its card or in that notice. A community one opens with its switch.

On a Mac, one that gets stuck can hold up Tisty's window too. If it does, quit with **⌘Q**, which takes a few seconds there, and open Tisty again. The red button answers too, but it only hides the window if you chose to keep Tisty in the menu bar. If it happens twice in a row, Tisty opens without any plugin and a notice says **Plugins are paused**: press **Load them again** to bring them back. What you had saved is not lost.

What was already saved does not change. If you had something unsaved in a diagram's window, the window offers **Copy**, and Tisty's main window keeps another copy until you close it. Only the name you were typing at that moment is lost.

If Tisty cannot start while it loads one, it starts without it. Its card says **Failed**. If it is Tisty's, press **Turn on again**; if it is from the community, **Load them again**, at the top of the page.

## Not the Tisty plugin for your agent

The **Tisty plugin** for Claude Code is something else: you install it in your agent, not in Tisty, and it connects the two. [With a plugin](Agents-and-MCP#with-a-plugin) covers it.
