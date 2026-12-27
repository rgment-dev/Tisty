# Create a plugin with an AI agent

You can create a plugin with Claude Code, GitHub Copilot, Codex, Cursor or another agent. The [rules](rules.md) are the same, and the author answers for the result.

## Documentation for agents

An agent can read these resources directly:

| Resource | Content |
| :-- | :-- |
| [`llms.txt`](https://plugins.tisty.app/llms.txt) | The index of the guide, with a summary of each page |
| [`llms-full.txt`](https://plugins.tisty.app/llms-full.txt) | The whole guide in one file, with the API reference |
| Any page with `.md` at the end of its address | That page in Markdown, such as [`rules.md`](https://plugins.tisty.app/rules.md) |
| [`openrpc.json`](https://plugins.tisty.app/openrpc.json) | The API specification in [OpenRPC](https://open-rpc.org) format |
| `sdk/README.md` | The manual of the SDK, included in every project |
| `sdk/api.d.ts` | The types of every call, included in every project |

In the web guide, each page also has the button **Copy as Markdown**, to paste it into a conversation.

## How to start

1. Create the project, as in [Create your first plugin](first-plugin.md#step-1-create-the-project).

2. Open the folder with your agent and describe the plugin. For example:

   ```text
   Read README.md and sdk/README.md of this project, and the rules at
   https://plugins.tisty.app/rules.md
   The rest of the guide is in https://plugins.tisty.app/llms.txt
   I want a plugin that shows the overdue tasks grouped by list.
   Ask only for the permissions it needs. Write the tests and run
   npm run check until it ends without errors.
   ```

3. Install the plugin in Tisty and try it.

## What to review before publishing

- **Permissions:** the plugin uses every one it asks for, and the reasons are real.
- **Description:** it says what the plugin does, without features that do not exist.
- **Network:** it connects only to the sites it needs.
- **Tests:** they check the behaviour, and not only that the code runs.
- **SDK:** there are no changes in `sdk/`.
