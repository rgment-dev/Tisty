# API reference

The calls of the API are grouped by topic. Most of them are made by the plugin to Tisty with `call`. The rest are made by Tisty to the plugin, which receives them with `onAsked` or `onCommands`.

If you do not know which one you need, start with [What you want to do](what-you-want-to-do.md).

<!-- reference:groups -->

This file does not include the table of topics or the entries: they are in the [web guide](https://plugins.tisty.app/api). To read the parameters and the answer of each call without the web, open `sdk/types/1.1.d.ts` in your plugin; `sdk/api.d.ts` leads to that file. In the repository, what each call does is in [`reference/en`](https://github.com/rgment-dev/Tisty/tree/main/docs/plugins/reference/en).

## How to read an entry

Each call states:

- **Permission:** the one the plugin needs and its [risk level](permissions.md#risk-levels).
- **Since:** the version of the API it first appeared in.
- **Parameters and answer:** with their type. The types of each topic are at the end of its page.
- **Limits:** how many times it can be used and how long it can take.
- **Errors:** the reasons Tisty may refuse it for. [Errors and limits](errors.md) explains them all.

## Common formats

| Data | Format |
| :-- | :-- |
| Id | Text. Treat it as an opaque value and do not build it. |
| Day | `2026-12-21` |
| Day with an hour | `2026-12-21T09:30`, in the time zone of the computer |
| Instant | `2026-12-21T18:08:00Z` |

## OpenRPC specification

The whole API is available in [OpenRPC](https://open-rpc.org) format, to generate code or use it with other tools: [`openrpc.json`](https://plugins.tisty.app/openrpc.json).
