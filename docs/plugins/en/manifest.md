# Manifest

`manifest.json` describes the plugin: who makes it, what it adds to Tisty and which permissions it asks for. Tisty reads it without running the plugin's code, and rejects the manifest if it has a field it does not know.

## Example

```json
{
  "id": "my-plugin",
  "name": "My plugin",
  "version": "1.0.0",
  "api": "1.1.0",
  "tisty": ">=1.62.0",
  "description": "Lists the open tasks.",
  "categories": ["planning"],
  "author": { "name": "Ana", "url": "https://github.com/ana" },
  "repository": "https://github.com/ana/my-plugin",
  "license": "MIT",
  "platforms": ["windows", "macos"],
  "permissions": [
    { "id": "tasks.read", "required": true, "why": "Show your open tasks." },
    { "id": "ui.views", "required": true, "why": "Add the view of your open tasks." }
  ],
  "contributes": {
    "views": [{ "id": "open", "title": "Open tasks", "icon": "list", "entry": "view.html" }]
  }
}
```

## Required fields

| Field | Type | Description |
| :-- | :-- | :-- |
| `id` | `string` | Unique id: 3 to 40 lowercase letters, numbers or dashes, with a letter first. It cannot be changed after publishing. |
| `name` | `string` | Name of the plugin. Maximum 60 characters. |
| `version` | `string` | Version of the plugin, such as `1.0.0`. |
| `api` | `string` | Version of the API it was written for. |
| `tisty` | `string` | First version of Tisty it works in, such as `>=1.62.0`. |
| `description` | `string` | What the plugin does. Maximum 300 characters. |
| `author` | `object` | Name (`name`) and address (`url`) of the author. |
| `repository` | `string` | Address of the repository on GitHub. |
| `license` | `string` | One of the [accepted licences](libraries.md#accepted-licences). |
| `platforms` | `string[]` | Systems it works on: `windows`, `macos` or `linux`. |
| `permissions` | `object[]` | [Permissions](permissions.md) it asks for. |
| `contributes` | `object` | What it [adds to Tisty](#contributes). |

## Optional fields

| Field | Type | Description |
| :-- | :-- | :-- |
| `categories` | `string[]` | One or two [categories](#categories). The directory requires them. |
| `keywords` | `string[]` | Words for the search. Maximum 8, of up to 30 characters. |
| `about` | `string` | Longer description, in plain text. Maximum 1,000 characters. |
| `icon` | `string` | [Icon](#icons) of the plugin in Settings. Without it, the one of its first view or menu option. |
| `awake` | `boolean` | Keeps `index`, the [background code](how-it-works.md), running at all times. |
| `bundles` | `object[]` | [Libraries](libraries.md) included in the plugin. |
| `uses` | `string[]` | Libraries lent by Tisty. Today it is `mermaid@13`, only for a plugin that draws the `mermaid` blocks. |
| `linked` | `string[]` | Files a plugin may ask for with `linked.ask`, from API 1.0. Since 1.1, use [`places.ask`](api.md), which does not need this field. |
| `documents` | `object[]` | Types of document of the plugin's own. |
| `theme` | `object` | Colours for the light (`light`) and dark (`dark`) modes. |

## Categories

| Value | Name in Tisty |
| :-- | :-- |
| `developers` | Development |
| `writing` | Writing |
| `planning` | Tasks and planning |
| `visuals` | Diagrams and visuals |
| `agents` | Agents and AI |
| `integrations` | Integrations |
| `personal` | Personal |
| `appearance` | Appearance |

## contributes

Each item has an id (`id`) and a title (`title`), unless the table says otherwise. [What a plugin can add](what-it-can-add.md) explains when to use each one.

### views

| Field | Description |
| :-- | :-- |
| `icon` | [Icon](#icons) of the entry in the sidebar. |
| `entry` | HTML file of the view. |
| `header` | Who draws the header: `tisty` (default) or `own`, the plugin. |
| `ahead` | Up to 3 read calls Tisty makes in advance while the view opens. |
| `opening` | What is shown while the view opens: `tisty` (default), Tisty's own wait; `own`, what the view draws; `until-asked`, Tisty's wait until the view has made every call in `ahead`. |

### commands

They have only `id` and `title`. The code that runs them is registered with `onCommands`.

### bars

| Field | Description |
| :-- | :-- |
| `where` | Menu it appears in: `doc`, `task`, `folder`, `list`, `view` or `block`. |
| `command` | Command it runs. |
| `icon` | [Icon](#icons) of the option. |
| `when` | Condition to show it: types of document (`kinds`), locked (`locked`), archived (`archived`) or, in `folder`, which folder of agents it is for (`agents`) and whether it syncs (`syncs`). |
| `menu` | In `block`, says that the button opens a menu. |
| `reason` | Text that explains why it is disabled. |

In `folder`, `agents` needs the `agents.read` permission: `"agents": "root"` shows the option only in the **Agents** folder, and `"agents": "assistant"` only in the folders of an agent of this computer. `syncs` can only be used together with `agents`: with `true`, the option appears while the folder, or that agent, syncs; with `false`, while it is paused. If the whole folder is paused, no option of an agent with `syncs` appears.

In `folder`, `{name}` in the title, once, is replaced by the name of the folder, or by the name of the agent with `"agents": "assistant"`. Tisty writes it and your plugin does not receive it. The name of a folder needs API 1.1.

With API 1.1, `"folder": "chosen"` shows an option of `doc` or `folder` only inside the folders the person has your plugin show, and `"folder": "root"` shows an option of `folder` only in folders that are in no other. In `folder`, `"folder": "told"` shows it only in the folders your plugin names in `folders` of `ui.setItems`, not in what is below them, and in none until it names them. An option with `folder` appears only where your plugin may read.

### blocks

They have no `id`.

| Field | Description |
| :-- | :-- |
| `language` | Language of the code block: the id of the plugin, a colon and a name. |
| `entry` | HTML file that shows the block in the document. |
| `window` | HTML file of the window to change it. |
| `picture` | HTML file that draws the block to print and export. |
| `starter` | Initial content of a new block. Maximum 2,000 characters. |

### settings

| Field | Description |
| :-- | :-- |
| `kind` | `toggle`, `choice`, `text`, `number`, `folder`, `list` or `secret`. |
| `hint` | Help text. Maximum 200 characters. |
| `default` | Initial value. Mandatory in `toggle`, `choice`, `text` and `number`. |
| `options` | Options of `choice`, each with `id` and `title`. |
| `min`, `max`, `step` | Limits and interval of `number`. |
| `host` | In `secret`, the site Tisty may send the key to. |

### captures

| Field | Description |
| :-- | :-- |
| `icon` | [Icon](#icons) of the mode. |
| `hint` | Help text of the field. |
| `to` | Text that says where what is written goes. |
| `most` | Maximum number of characters. |
| `shortcut` | `true` if the mode can have a shortcut of its own. The person picks the keys in Settings; until then it has none. |

### sheets

They have no `id` or `title`.

| Field | Description |
| :-- | :-- |
| `kind` | Type of document it shows. |
| `entry` | HTML file of the sheet. |
| `row` | Entry of the type in the sidebar and in the command palette, with its `title` and its [`icon`](#icons). Tisty draws it while your plugin shows the type. It opens the document of that type and creates it if there is none; for the diary, it opens today's page. Its title is translated in `sheets`, by `kind`. |
| `menu` | Up to 3 commands for the menu of that entry. |
| `panel` | `shown`, to keep the panel at the right of the document, or `hidden` (default). |
| `hides` | Options left out of the menu of the document: `new-page`, `move`, `duplicate`, `languages` and `width`. |

No plugin can hide the options that keep what is written with the person: copy, export, lock, archive, delete, the earlier versions and seeing the document as Markdown. If the plugin fails, is turned off or removed, or the person asks to see the document as Markdown, everything comes back.

### create

| Field | Description |
| :-- | :-- |
| `language` | Language of the block it creates. |
| `folder` | Accepted for compatibility: it does nothing. |
| `starts` | Templates offered, each with `id`, `title` and the file (`source`). |

### cards and trees

They show the folder of agents. `root` is always `agents`. A card also has `entry`, its HTML file, and can say in `shows` what it draws by itself: `proposal`, the change of an agent that waits for the person, which needs `agents.resolve`. Without it, Tisty tells that change under the document. With `"reading": true`, the document opens to be read, and the card opens it for writing with [`card.setEditing`](api.md). Without it, the document opens for writing. The rows are declared with `sections`, `states`, `notes` and `actions`, and sent with [`tree.show`](api.md). A section and a document can carry an [icon](#icons) (`icon`), which is optional. A card also takes `panel` and `hides`, as a [sheet](#sheets) does, and `ahead`, up to 3 read calls Tisty makes in advance about the document of the card. With API 1.1, `ahead` also takes `mirror.list` and `reviews.list`: the card receives that answer when it asks with exactly `{ of: { doc: id } }`.

A tree also sets how the folder looks and what opens with it. All of it is optional.

| Field | Content |
| :-- | :-- |
| `folder` | Name (`title`), `icon` and color (`hue`) of the folder. Without `icon` or `hue`, it keeps the ones Tisty gives it. |
| `page` | HTML file the person sees when they open the folder. |
| `opens` | Ids of what the page can be asked to open, such as a form. A command opens it with [`ui.open`](api.md) and `page`. |
| `hides` | Options left out of the menus of the folder: `new-doc`, `new-folder`, `import`, `rename`, `move` and `pack`. |

With `page`, the folder appears in the sidebar even before it is created. The page knows what to open from [`folder.changed`](api.md). The top 44 pixels move the window, as in a view with its own header. If the page breaks its connection with Tisty or does not answer within 10 seconds, or the plugin is turned off or removed, the folder opens as any other one. The same happens when an error of your code leaves the page empty as it opens: the `sdk` folder of the template tells Tisty. Once the page shows something, it stays, so tell the person there what went wrong.

No plugin can hide the options to hide, archive or delete the folder.

## accounts

Since API 1.1. The `network.signIn` permission, inside `permissions`, names in `accounts` the services where the person can sign in with [`network.signIn`](api.md). It takes 1 to 5 services.

```json
{
  "id": "network.signIn",
  "required": false,
  "accounts": [
    {
      "signInAt": "https://example.com/oauth/authorize",
      "keyFrom": "https://example.com/oauth/token",
      "hosts": ["api.example.com"]
    }
  ],
  "why": "Show what you have in your account."
}
```

| Field | Description |
| :-- | :-- |
| `signInAt` | Address where the person signs in. No two services share it. |
| `keyFrom` | Address the key comes from. |
| `hosts` | 1 to 5 hosts, without repeats, that the key goes to. |

Both addresses start with `https://` and have no port, user, `?` or `#`. Every host, in the addresses and in `hosts`, is a domain name, not an IP address or `localhost`, and in `hosts` it is written in lowercase. A service with a name of the person's own network, such as one ending in `.local`, is never given to the plugin.

## Icons

`puzzle`, `grid`, `list`, `chart`, `calendar`, `star`, `bolt`, `book`, `layout`, `code`, `table`, `kanban`, `flag`, `tag`, `clock`, `map`, `bell`, `pencil`, `leaf`, `network`, `robot`, `idea`, `book-heart`, `graph`, `wand`, `hook`, `list-check`, `brain`, `shapes`, `pause`, `refresh` and `download`.

## Limits

| Item | Maximum |
| :-- | :-- |
| Commands | 30 |
| Menu options | 20 |
| Settings | 20 |
| Blocks | 10 |
| Types of document | 10 |
| Views, sheets, cards and capture modes | 5 of each |
| Title of an item | 60 characters |
| Reason of a permission | 200 characters |
| Files in the package | 2,000 |
| Compressed package | 2 MB |
