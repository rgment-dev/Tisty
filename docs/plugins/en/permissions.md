# Permissions

A permission authorizes the plugin to read data or perform an action. The plugin declares the ones it needs, and the person decides which ones to authorize. They can take them back at any time.

## How to ask for a permission

Declare each permission in `permissions`, inside `manifest.json`:

```json
"permissions": [
  {
    "id": "tasks.read",
    "required": true,
    "why": "Show your open tasks."
  },
  {
    "id": "network.fetch",
    "required": false,
    "hosts": ["api.example.com"],
    "why": "Get today's weather from api.example.com."
  }
]
```

| Field | Description |
| :-- | :-- |
| `id` | The permission being asked for. |
| `required` | Whether the plugin needs it to work. |
| `why` | The reason, in 200 characters at most. The person reads it before deciding. |

## Required and optional

| Type | On installation | If the person takes it back |
| :-- | :-- | :-- |
| **Required** | Without it, the plugin is not installed. | The plugin is paused. |
| **Optional** | It is unticked by default. The person chooses whether to authorize it. | The plugin keeps working, without that feature. |

Some permissions can only be asked for as optional, because the person must decide on them separately: among them, `docs.locked`, `notices.show`, `talks.send`, `device.record`, `secrets.pass` and `sends.confirmed`. The [list of permissions](permissions-list.md) says which.

Each permission opens a single part of the API and works without the others. For example, keeping a folder in step does not require reading earlier versions.

If a new version asks for another required permission, the plugin is paused until the person answers. An optional one arrives turned off, and the plugin asks for it with `permissions.ask` when it is going to use it.

### Delicate permissions

`mirror.obeyed`, `mirror.runnable`, `network.local`, `device.record`, `secrets.pass`, `sends.confirmed` and `talks.send` can do the most harm. The person does not give them on installation: they read what may happen and turn them on in **Delicate**, in the settings of the plugin. Ask for them as optional, and with `permissions.ask` when they are needed.

## Risk levels

| Level | What it allows | Examples |
| :-- | :-- | :-- |
| **Minimal** | Reading tasks and documents, or adding parts to the interface | `tasks.read`, `docs.read`, `ui.views` |
| **Medium** | Creating or changing content, or copying and saving files | `tasks.change`, `docs.write`, `files.add` |
| **Risky** | Connecting to the internet, reading private documents or earlier versions, or bringing files from a folder | `network.fetch`, `docs.private`, `history.read`, `mirror.in` |
| **Critical** | Writing files outside Tisty, talking with an agent or running programs | `mirror.out`, `talks.open`, `processes.run` |

To publish in the directory, a moderator approves the first version that asks for a risky permission and every version that asks for a critical one. The [rules](rules.md#review) give the other cases. If the plugin is installed from a folder or a `.zip`, the person accepts them one by one.

## Limiting the scope

Some permissions carry a field that sets their scope. In some it is optional and in others it is mandatory.

| Field | Limits the permission to… | Permissions | Mandatory |
| :-- | :-- | :-- | :-- |
| `list` | One task list | `tasks.read`, `tasks.write`, `tasks.journal` | No |
| `folder` | One folder of documents | `docs.read`, `docs.write` | No |
| `hosts` | The sites listed | `network.fetch` | Yes |
| `event` | One kind of change: `tasks`, `docs`, `links` or `sync` | `events.hear` | Yes |
| `kind` | One type of document | `docs.private`, `ui.sheets`, `ui.sheets-others` | Yes |

In `list` and `folder` you write a suggested name, such as `"folder": "Recipes"`, and the person chooses the real list or folder. A smaller scope gives more confidence to whoever installs the plugin.

To use two scopes of the same permission, declare the permission twice. For example, `events.hear` with `"event": "tasks"` and again with `"event": "docs"`.

## What the person chooses as they use it

The folder, the file, the site and the agent are not written in the manifest. The person chooses them in a window of Tisty when they are needed, and can remove them in **Settings**. The plugin gets a name to use them, never the path.

If Tisty finds a key or a password in a file or in what an agent answers, it hands it over hidden and says in `veiled` how many it hid. The file is not refused.

## Recommendations

- **Ask only for what is necessary.** `npm run check` rejects a permission the plugin does not use.
- **Write a specific reason.** “Get today's weather from api.example.com”, and not “Needed to work”.
- **Use optional permissions** for secondary features.
- **Check before you offer.** `permissions.check` says what a call lacks without making it: use it so as not to show a button that will not work.
- **Handle the refusal.** Tell the person which feature is not available and why. The exception is `ui.open`: if it is refused, Tisty already tells them.
