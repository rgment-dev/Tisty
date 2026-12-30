# Tisty plugins

Plugins add features to Tisty: pages, commands, blocks for documents and connections to other services. You can create one for your own use or publish it in Tisty's directory.

A plugin is only a page and a manifest: it needs no server and no program of its own, because the API and its SDK give it everything it uses.

To start, you need Node.js 22.18, Git, Tisty 1.61, Edge or Chrome and basic knowledge of TypeScript.

Each call of the API is a loose piece with its own permission. You combine the ones you need, and Tisty does the hard part: keeping files in step, saving versions, joining changes and asking the person.

## What Tisty is

Tisty is a desktop application for Windows and macOS, and for Linux in beta. It keeps a person's tasks and documents on their own computer. If they want, their AI agents can work there too.

| Word | What it means |
| :-- | :-- |
| **Task** | Something to do. It can have steps, notes and a page. Once completed, it goes to the archive. |
| **Document** | A text in Markdown to keep and come back to. |
| **List** | Groups tasks. |
| **Folder** | Groups documents. |
| **Action palette** | A search box for actions. It opens with `Ctrl`/`⌘` + `Shift` + `P`. |
| **Quick capture** | A small field to write something down from any program, without opening the Tisty window. |

To use it for the first time, read the [Tisty docs](https://www.tisty.app/docs/).

## Where to start

| If you want to… | Read |
| :-- | :-- |
| Create a plugin and see it in Tisty | [Create your first plugin](first-plugin.md) |
| Know how to do what you have in mind | [What you want to do](what-you-want-to-do.md) |
| Understand how it runs and what its limits are | [How a plugin works](how-it-works.md) |
| Know what may be published | [Rules for plugins](rules.md) |
| Choose where in Tisty it is seen | [What a plugin can add](what-it-can-add.md) |
| Publish it in the directory | [Prepare your plugin](prepare.md) |
| Look up a call, a permission or an error | [API reference](api.md) |

## Contents

| Part | Pages |
| :-- | :-- |
| Start | [Create your first plugin](first-plugin.md) · [How a plugin works](how-it-works.md) · [Rules for plugins](rules.md) |
| Create | [What you want to do](what-you-want-to-do.md) · [Ideas to start](ideas.md) · [What a plugin can add](what-it-can-add.md) · [Permissions](permissions.md) · [Communication with Tisty](communication.md) · [Appearance](appearance.md) · [Languages](languages.md) · [Libraries](libraries.md) · [Tests](tests.md) · [Keep the plugin up to date](updates.md) |
| Publish | [Prepare your plugin](prepare.md) · [Propose your plugin](propose.md) · [Review](review.md) · [New versions and withdrawal](versions.md) |
| Reference | [API reference](api.md) · [List of permissions](permissions-list.md) · [Errors and limits](errors.md) · [Manifest](manifest.md) · [SDK](sdk.md) · [API changes](changes.md) |
| For agents | [Create a plugin with an AI agent](with-an-agent.md) |

## Official plugins

Tisty maintains five plugins with the same API. Their code is public and serves as an example: [Agents](https://github.com/rgment-dev/tisty-plugin-agents), [Brainsty](https://github.com/rgment-dev/tisty-plugin-brainsty), [Diagrams](https://github.com/rgment-dev/tisty-plugin-diagrams), [Diary](https://github.com/rgment-dev/tisty-plugin-diary) and [Ideas](https://github.com/rgment-dev/tisty-plugin-ideas).

## Help

- To ask a question, open a [question on GitHub](https://github.com/rgment-dev/Tisty/issues/new?template=question.yml).
- To report a vulnerability, follow the [security policy](https://github.com/rgment-dev/Tisty/blob/main/SECURITY.md). Do not open a public issue.
