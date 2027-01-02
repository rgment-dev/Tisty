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

`docs.locked`, `notices.show` and `agents.sessions` can only be asked for as optional.

Since API 1.1, `device.record`, `network.local`, `mirror.obeyed`, `mirror.runnable`, `secrets.pass` and `sends.confirmed` can also only be asked for as optional. They are not given at installation: the person turns each one on in the plugin's settings, once the plugin uses it.

If a new version asks for another permission, the person sees it when they press **Update**, and the version they have keeps working until they answer. Without accepting a required one, the new version is not installed. An optional one they leave unticked stays off, and Tisty asks for it when the plugin uses it.

## Risk levels

| Level | What it allows | Examples |
| :-- | :-- | :-- |
| **Minimal** | Reading tasks and documents, adding parts to the interface or keeping versions | `tasks.read`, `ui.views`, `history.keep` |
| **Medium** | Creating or changing content, or opening and saving files the person chooses | `docs.write`, `tasks.change`, `files.pick` |
| **Risky** | Connecting to the internet, reading reserved documents or reading a folder of the computer | `network.fetch`, `docs.private`, `files.read` |
| **Critical** | Writing files outside Tisty, changing the agents or running programs | `mirror.out`, `agents.write`, `processes.run` |

To publish in the directory, a moderator approves the first version that asks for a risky permission and every version that asks for a critical one. The [rules](rules.md#review) give the other cases. If the plugin is installed from a folder or a `.zip`, the person accepts them one by one.

## Limiting the scope

Some permissions carry a field that sets their scope. In some it is optional and in others it is mandatory.

| Field | Limits the permission to… | Permissions | Mandatory |
| :-- | :-- | :-- | :-- |
| `list` | One task list | `tasks.read`, `tasks.write`, `tasks.journal`, `tasks.change`, `tasks.close` | No |
| `folder` | One folder of documents | `docs.read`, `docs.write`, `docs.add`, `docs.organize`, `mirror.in`, `mirror.out`, `activity.read` and those of `history` and `reviews` | No |
| `hosts` | The sites listed | `network.fetch` | Yes |
| `event` | One kind of change: `tasks`, `docs`, `links` or `sync`. Since API 1.1, also `mirrors` or `reviews` | `events.hear` | Yes |
| `kind` | One type of document | `docs.private`, `ui.sheets`, `ui.sheets-others` | Yes |
| `accounts` | The [services](manifest.md#accounts) listed | `network.signIn` | Yes |
| `programs` | The programs listed | `device.programs` | Yes |

In `list` and `folder` you write a suggested name, such as `"folder": "Recipes"`, and the person chooses the real list or folder. Ask for a single list or folder if the plugin does not need the others.

To use two scopes of the same permission, declare the permission twice. For example, `events.hear` with `"event": "tasks"` and again with `"event": "docs"`.

Since API 1.1, `"event": "mirrors"` also needs `mirror.in`, `mirror.out`, `mirror.obeyed` or `mirror.runnable`, and tells when what `mirror.list` returns changes. `"event": "reviews"` needs `reviews.propose` or `reviews.read`, and tells when what `reviews.list` returns changes.

## Recommendations

- **Ask only for what is necessary.** `npm run check` rejects a permission the plugin does not use.
- **Write a specific reason.** “Get today's weather from api.example.com”, and not “Needed to work”.
- **Use optional permissions** for secondary features.
- **If a permission is missing,** show which feature is not available and which permission turns it on.
