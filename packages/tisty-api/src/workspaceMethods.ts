// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type {
  DocsAddEntryArgs,
  DocsAppendArgs,
  DocsCreateArgs,
  DocsCreateFolderArgs,
  DocsDeleteEntryArgs,
  DocsDrawArgs,
  DocsGetArgs,
  DocsListArgs,
  DocsListBlocksArgs,
  DocsListEntriesArgs,
  DocsListFoldersArgs,
  DocsMoveArgs,
  DocsMoveEntryArgs,
  DocsOpenLinkArgs,
  DocsRemoveEntriesArgs,
  DocsSearchArgs,
  DocsSetFieldsArgs,
  DocsUnflagArgs,
  DocsUpdateArgs,
  DocsUpdateEntryArgs,
  LinksGetCardArgs,
  LinksGetFileArgs,
  LinksGetNetworkArgs,
  LinksGetPreviewArgs,
  TasksAddNoteArgs,
  TasksCloseArgs,
  TasksCreateArgs,
  TasksGetArgs,
  TasksListArgs,
  TasksListListsArgs,
  TasksListNotesArgs,
  TasksListRecordsArgs,
  TasksSearchArgs,
  TasksUpdateArgs,
} from "./args";
import type {
  DocAgreed,
  DocDrawn,
  DocEntries,
  DocRead,
  DocsListed,
  DocWritten,
  EntryDeleted,
  EntryMoved,
  FileFacts,
  LinkCard,
  ListOfFolderCard,
  ListOfListCard,
  ListOfTaskCard,
  ListOfTaskNote,
  ListOfTaskRecord,
  Network,
  NoteWritten,
  Preview,
  SomeOfBlockFound,
  SomeOfDocFound,
  SomeOfTaskFound,
  TaskRead,
  TaskWritten,
} from "./cards";
import type { Settled } from "./shapes";

export interface WorkspaceMethods {
  /**
   * Lists the documents the plugin reaches. Up to 500 at a time, oldest first, without their words.
   * A locked or archived one comes only with docs.locked. A folder that is not there, or out of its
   * reach, gives none. With every, only those that meet it, none when it names a folder or a
   * document out of reach, and apart names the ones nobody can tell yet. They come by age: to show
   * them as the sidebar does, take every page and sort by position. Permission `docs.read`
   * (minimal) or `docs.private` (risky). Part of it needs `docs.locked` (medium) too. Since 1.0.
   */
  "docs.list": { args: DocsListArgs; value: DocsListed };
  /**
   * Reads one document the plugin reaches. A locked or archived document is read only with
   * docs.locked. Permission `docs.read` (minimal) or `docs.private` (risky). Part of it needs
   * `docs.locked` (medium) too. Since 1.0.
   */
  "docs.get": { args: DocsGetArgs; value: DocRead };
  /**
   * Lists the entries of one document the plugin reaches. A day in the diary, a note in the sheet
   * of ideas or in a document seen as notes, and in any other what goes from a heading to the next
   * one. The title and the fields at the top are left out. Up to 200 at a time, in the order of the
   * document, and an answer always holds one at least. A locked or archived document is read only
   * with docs.locked. To a plugin made for 1.1 each entry and each piece comes with an id that
   * lasts and a print of its own, and the title of a note comes apart from its words. Permission
   * `docs.read` (minimal) or `docs.private` (risky). Part of it needs `docs.locked` (medium) too.
   * Since 1.0.
   */
  "docs.listEntries": { args: DocsListEntriesArgs; value: DocEntries };
  /**
   * Draws entries of one document the plugin reaches. HTML ready to put on the page, to be seen
   * with words.css of the sdk: its pictures from an address of the plugin that Tisty serves as the
   * page shows each, its formulas as MathML and its diagrams drawn, in the light or dark Tisty
   * wears now. Up to 20 entries and 8 million characters at a time, and next brings what did not
   * fit or was not ready in time. A task or a document it cites shows the words written in the
   * document. A sound and a film play in place or are a card that opens them, by the computer, and
   * a page never counts on which element brings them. Put it on the page as it comes: with its
   * elements or their attributes taken out or changed, a sound, a film or the preview of a link may
   * stop working. Only loading may be changed, in a picture, to bring it before it is seen. Each
   * address lasts until the plugin closes. A page shows or plays what is there and learns how large
   * and how long it is, but may not read its bytes. A file on a line of its own is a card, and so
   * is a picture only the cloud holds. In a sentence they are links, and so is a picture from the
   * internet: nothing is asked of it. A link to another document also carries data-glance: kept as
   * it is, Tisty shows a preview of that document when the person rests the pointer on the link,
   * and the page is told nothing of it. A widget is a card too. docs.openLink opens what a card
   * stands for. A note among the words of a day keeps its paper, its color, its tilt and its pin or
   * tape. The headings are left out: docs.listEntries says them. Takes no words of the plugin, only
   * entries. Entries go by the ids docs.listEntries gives, and with no print they are drawn as they
   * are now. htmlCharacters counts the characters of the HTML before its diagrams are drawn, so
   * what arrives may be longer, and the first item comes whole even when it alone passes it.
   * Permission `docs.read` (minimal) or `docs.private` (risky). Part of it needs `docs.locked`
   * (medium) too. Since 1.0.
   */
  "docs.draw": { args: DocsDrawArgs; value: DocDrawn };
  /**
   * Lists the folders the plugin reaches. In the person's order. With docs.private alone, the ones
   * that hold a document of its type. Permission `docs.read` (minimal) or `docs.private` (risky).
   * Since 1.0.
   */
  "docs.listFolders": { args: DocsListFoldersArgs; value: ListOfFolderCard };
  /**
   * Opens one link of a document the plugin reads, by its number. Once for a click or a key in the
   * frame that asks, within a second, or once for a command the person ran while it runs. Tisty
   * reads where the link leads from the document, so the plugin never chooses the address. It opens
   * as it does from the page: a document or a task in Tisty, a file in its program, and an address
   * in the browser. Tisty shows the person the whole address first, unless they wrote it or said to
   * always open that site, and the answer says nothing of what they decide. In a document the
   * plugin wrote in they see each one, until they approve what it says, as they do in the page of a
   * task, and so they do of a plugin that may talk with an agent, or ever did, when it is not
   * theirs. Permission `docs.read` (minimal) or `docs.private` (risky), and also `ui.open`
   * (minimal). Part of it needs `docs.locked` (medium) too. Since 1.0.
   */
  "docs.openLink": { args: DocsOpenLinkArgs; value: null };
  /**
   * Puts a text in place of all a document says. Only while print names what it says now. Tisty
   * keeps what it said before in its history, and tells the person unless the entry is their own.
   * Permission `docs.write` (medium). Since 1.0.
   */
  "docs.update": { args: DocsUpdateArgs; value: DocWritten };
  /**
   * Adds a text at the end of a document. Tisty keeps what it said before in its history, and tells
   * the person unless the entry is their own. In one an assistant obeys, only for a plugin that may
   * add in the folder of assistants itself, and the person reads it whole before it is written.
   * With no click or key of the person, a plugin with reviews.propose leaves it waiting for them,
   * and the answer names it in review; they read it as it would be when they open it. Permission
   * `docs.write` (medium) or `docs.add` (medium). Part of it needs `reviews.propose` (minimal) too.
   * Since 1.0.
   */
  "docs.append": { args: DocsAppendArgs; value: DocAgreed };
  /**
   * Adds an entry to a type, the way that type is written. Under today for a type written by days,
   * or one more for a type written by entries. It is the person's own word when they pressed or
   * typed in the sheet of the plugin they chose for that type right before, once for each write, or
   * when its words are the ones they wrote in the quick capture. In a document that is there
   * already, it is only while that sheet shows that very document. Otherwise it is the plugin's,
   * and in a type written by days its words go under the minute and the plugin's name. A note under
   * a day holds up to 140 characters, and an entry as many as its type takes. With doc in place of
   * kind, it goes in any document docs.listEntries reads: a note where the document is seen as
   * notes, and a section anywhere else. A document written by days takes its entries by kind. No
   * byte of the others changes, and the answer names the new one by an id that lasts. Permission
   * `docs.write` (medium) or `docs.add` (medium). Since 1.0.
   */
  "docs.addEntry": { args: DocsAddEntryArgs; value: DocWritten };
  /**
   * Creates a document in a folder the plugin reaches, or loose, or several at once. Loose is only
   * for a plugin that reaches every document: one kept to a folder has to name it. Tisty tells the
   * person. One whose header has agent is for an assistant: only a plugin that may add in the
   * folder of assistants itself makes it, once the person read it whole and said yes. Left out, its
   * folder is the one its header asks for, and there on-{computer} stands for this computer. With
   * no click or key of the person, a plugin with reviews.propose leaves it waiting for them, and
   * the answer names it in review; they read it as it would be when they open it. With items it
   * creates up to 50 in one call, all of them or none, each in the folder it names, and things
   * names each one: either every one is for an assistant, and the person reads them all before one
   * yes, or none is. The SKILL.md of a skill goes before its other files. Several for an assistant
   * are never left waiting for the person. Permission `docs.write` (medium) or `docs.add` (medium).
   * Part of it needs `reviews.propose` (minimal) too. Since 1.0.
   */
  "docs.create": { args: DocsCreateArgs; value: DocAgreed };
  /**
   * Lifts the mark an assistant left on an idea. The words stay as they are. Permission
   * `docs.write` (medium). Since 1.0.
   */
  "docs.unflag": { args: DocsUnflagArgs; value: DocWritten };
  /**
   * Moves an entry from a document written by entries, such as the ideas, or shown as notes, to a
   * task, another document or the diary. It is written there first and taken off here next, so it
   * may be in both places, never in none: removed says which. A task also needs tasks.write, and is
   * the person's. It is the person's own word on the terms docs.addEntry says. In a task, its words
   * are read as Tisty reads the ones a person captures: a date, a tag or the name of a list there
   * is becomes the task's. With no kind it stays in its document and goes before another, and no
   * byte of the others changes: a section goes with the ones under it, a note goes among the notes
   * or between the entries it can be in, and a day stays by its date. Permission `docs.write`
   * (medium). Part of it needs `tasks.write` (medium) too. Since 1.0.
   */
  "docs.moveEntry": { args: DocsMoveEntryArgs; value: EntryMoved };
  /**
   * Puts other words in one entry of a document, or in one piece of it. In any document
   * docs.listEntries reads, the diary too. A whole entry keeps its heading and its notes, which go
   * after the words; the words of others in it go with the ones it had. A note keeps its day, its
   * colour and its side. Once for each click or key in the sheet of the plugin, within a second.
   * Tisty keeps what the document said before in its history. It is the person's own word on the
   * terms docs.addEntry says. Its words, its colour and its mark change apart: what is left out
   * stays, and no other byte of the document changes. In a plugin made for 1.1 a note keeps its
   * title too, and only a type no plugin rewrites whole asks for the click or the key. Permission
   * `docs.write` (medium). Since 1.0.
   */
  "docs.updateEntry": { args: DocsUpdateEntryArgs; value: DocWritten };
  /**
   * Asks the person to take one entry out of a document, or one piece of it. Tisty shows the person
   * the lines that would go, and only their yes takes them out. A whole entry goes with its
   * heading, and a day with the last of its pieces, unless keepNotes leaves its notes. Once for a
   * click or a key in the sheet of the plugin, within a second. Tisty keeps what the document said
   * before in its history. No other byte of the document changes, but for the blank lines the entry
   * leaves behind. Permission `docs.write` (medium). Since 1.0.
   */
  "docs.deleteEntry": { args: DocsDeleteEntryArgs; value: EntryDeleted };
  /**
   * Searches the documents the plugin reads, best match first. It looks in titles and words with
   * Tisty's own search, and never says that something out of reach matched. A locked or archived
   * document is found only with docs.locked. In titles alone it counts for no limit, and a blank
   * query gives what was changed last. Permission `docs.read` (minimal) or `docs.private` (risky).
   * Part of it needs `docs.locked` (medium) too. Since 1.0.
   */
  "docs.search": { args: DocsSearchArgs; value: SomeOfDocFound };
  /**
   * Finds the plugin's own blocks in the documents it reads. The mermaid and mmd blocks are the
   * plugin's own only while it draws them, and so are those of a language that is nobody's, such as
   * csv: the person says who draws each. An archived document is never looked at, and a locked one
   * only with docs.locked. Permission `docs.read` (minimal) or `docs.private` (risky), and also
   * `ui.blocks` (minimal). Part of it needs `docs.locked` (medium) too. Since 1.0.
   */
  "docs.listBlocks": { args: DocsListBlocksArgs; value: SomeOfBlockFound };
  /**
   * Reads the links between the tasks and the documents the plugin reaches. With the tags and the
   * files beside them. It is null while Tisty has not read the links yet. Permission `links.read`
   * (minimal). Since 1.0.
   */
  "links.getNetwork": { args: LinksGetNetworkArgs; value: Network | null };
  /**
   * Reads what is beside one task or document. It names only what the plugin reaches. It is null
   * for a tag or a file, and while Tisty has not read the links yet. relations says in one list
   * what partOf, parts, origin, born, ideasFrom, ideas, pageOf, pages, languages, tags, files,
   * cites, mentions, citedBy and mentionedBy say apart. Permission `links.read` (minimal). Since
   * 1.0.
   */
  "links.getCard": { args: LinksGetCardArgs; value: LinkCard | null };
  /**
   * Reads the size of a file beside something the plugin reaches.  Permission `links.read`
   * (minimal). Since 1.0.
   */
  "links.getFile": { args: LinksGetFileArgs; value: FileFacts };
  /**
   * Reads a small picture of a file beside something the plugin reaches. Tisty draws it anew from
   * the picture, and never hands over the file. It is null for what is no picture, for one Tisty
   * cannot draw anew, as an SVG or an AVIF, and for a file that is not on this computer. One that
   * only the cloud holds is brought down when the page is in sight and the person pressed in it in
   * the last second, one for each press; if it takes longer than the call, a later one finds it
   * here. Permission `links.read` (minimal). Since 1.0.
   */
  "links.getPreview": { args: LinksGetPreviewArgs; value: Preview | null };
  /**
   * Lists the tasks the plugin reaches. Up to 500 at a time, oldest first. One that was dropped, or
   * put out of sight, is never told. A list that is not there, or out of its reach, gives none. So
   * does a filter that names a task out of its reach. Permission `tasks.read` (minimal). Since 1.0.
   */
  "tasks.list": { args: TasksListArgs; value: ListOfTaskCard };
  /**
   * Reads one task whole: its description, its steps and its page. An open one or a done one.
   * Permission `tasks.read` (minimal). Part of it needs `docs.read` (minimal) too. Since 1.0.
   */
  "tasks.get": { args: TasksGetArgs; value: TaskRead };
  /**
   * Lists the lists of tasks the plugin reaches. In the person's order. Permission `tasks.read`
   * (minimal). Since 1.0.
   */
  "tasks.listLists": { args: TasksListListsArgs; value: ListOfListCard };
  /**
   * Creates a task of the person's in a list the plugin reaches. From then on the plugin only
   * leaves notes on it, as on any other of theirs. A plugin kept to one list has to name it. Tisty
   * writes it as this computer's agent, signed by the plugin, and tells the person. With a source
   * that has a task already, open or done, it writes nothing and gives that one back; one the
   * person deleted or dropped is not made again. Where two computers make it before either syncs,
   * Tisty may keep only one, or leave both: called again with the same source, it gives back one
   * that stands. Permission `tasks.write` (medium). Part of it needs `notices.show` (medium) too.
   * Since 1.0.
   */
  "tasks.create": { args: TasksCreateArgs; value: TaskWritten };
  /**
   * Leaves a note in a task's journal. Also on a task of the person's. Tisty writes it as this
   * computer's agent and tells the person. Permission `tasks.write` (medium). Since 1.0.
   */
  "tasks.addNote": { args: TasksAddNoteArgs; value: NoteWritten };
  /**
   * Lists the notes in a task's journal. Newest first, each cut past 10,000 characters. A secret
   * Tisty knows by its shape comes cut out. Permission `tasks.journal` (medium) and `tasks.read`
   * (minimal). Since 1.0.
   */
  "tasks.listNotes": { args: TasksListNotesArgs; value: ListOfTaskNote };
  /**
   * Lists the pull requests, issues and pending items filed on a task. Each comes as it stands now.
   * Permission `tasks.journal` (medium) and `tasks.read` (minimal). Since 1.0.
   */
  "tasks.listRecords": { args: TasksListRecordsArgs; value: ListOfTaskRecord };
  /**
   * Searches the tasks the plugin reads, open and done. It finds a task by what tasks.get tells of
   * it: its title, description, tags, steps and, where docs.read reaches it, its page. It never
   * says that something out of reach matched. Permission `tasks.read` (minimal). Part of it needs
   * `docs.read` (minimal) too. Since 1.0.
   */
  "tasks.search": { args: TasksSearchArgs; value: SomeOfTaskFound };
  /**
   * Changes the fields, the tags and the folder of documents, and leaves their words alone. All of
   * them, or none. The person is told once, with a way to undo it. The fields that say what a
   * document is, such as kind, are not a plugin's to change, and tags have addTags and removeTags.
   * Any change to the header of a document written for an assistant, whom it is for among them, is
   * shown to the person first with every file it reaches, and only for a plugin let into the folder
   * of assistants itself: then nothing of the call is written before they say yes, and there is no
   * undo. With no click or key of the person, a plugin with reviews.propose leaves it waiting for
   * them, and the answer names it in review; they read it as it would be when they open it. A try
   * says nothing of a place that is already taken, only the call itself does. Permission
   * `docs.organize` (medium). Part of it needs `reviews.propose` (minimal) too. Since 1.1.
   */
  "docs.setFields": { args: DocsSetFieldsArgs; value: Settled };
  /**
   * Moves documents to a folder, changes their order or puts them away. All of them, or none. The
   * person is told once, with a way to undo it. Taking one out of the archive needs docs.locked
   * too: without it, it is out of the reach of the plugin. One an assistant obeys goes only for a
   * plugin let into the folder of assistants itself, and the person is shown first where it goes
   * and who reads it there: then nothing of the call is done before they say yes, and there is no
   * undo. With no click or key of the person, a plugin with reviews.propose leaves it waiting for
   * them, and the answer names it in review; they read it as it would be when they open it.
   * Permission `docs.organize` (medium). Part of it needs `docs.locked` (medium) and
   * `reviews.propose` (minimal) too. Since 1.1.
   */
  "docs.move": { args: DocsMoveArgs; value: Settled };
  /**
   * Makes a folder. The person is told, with a way to undo it. One with that name in the same place
   * is not made twice: it is told as made. Permission `docs.organize` (medium). Since 1.1.
   */
  "docs.createFolder": { args: DocsCreateFolderArgs; value: Settled };
  /**
   * Takes entries out of a document, one or several at once. All of them, or none. Tisty asks
   * nothing: it tells the person how many went and from which document, with a way to undo it that
   * puts each back in its place, beside whatever was written since. A whole entry goes with its
   * heading, and a day with the last of its pieces. No other byte of the document changes, but for
   * the blank lines they leave behind. In a type no plugin rewrites whole, only right after a click
   * or a key in the sheet of the plugin. docs.deleteEntry asks first. Permission `docs.write`
   * (medium). Since 1.1.
   */
  "docs.removeEntries": { args: DocsRemoveEntriesArgs; value: Settled };
  /**
   * Changes a task: its title, list, days, priority, reminders, tags and steps. What is left out
   * stays. The person is told, with a way to undo it, unless they did it with a click right before.
   * Permission `tasks.change` (medium). Part of it needs `notices.show` (medium) too. Since 1.1.
   */
  "tasks.update": { args: TasksUpdateArgs; value: Settled };
  /**
   * Closes a task as done, or opens it again. One that repeats goes on to its next day, and that
   * one comes back too. The person is told, with a way to undo it, unless they did it with a click
   * right before. Permission `tasks.close` (medium). Since 1.1.
   */
  "tasks.close": { args: TasksCloseArgs; value: Settled };
}
