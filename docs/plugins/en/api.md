# API reference

The calls of the API are grouped by topic. Most of them are made by the plugin to Tisty with `call`. The rest are made by Tisty to the plugin, which receives them with `onAsked` or `onCommands`.

If you do not know which one you need, start with [What you want to do](what-you-want-to-do.md).

<!-- reference:groups -->

The table of topics is shown in the [web guide](https://plugins.tisty.app/api), and is generated from [`openrpc.json`](https://github.com/rgment-dev/Tisty/blob/main/packages/tisty-api/contract/openrpc.json). In the repository, the texts of each call are in [`reference/en`](https://github.com/rgment-dev/Tisty/tree/main/docs/plugins/reference/en).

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

The contract is written in OpenRPC 1.3.2, and its types in JSON Schema draft-07. The messages between Tisty and the plugin are JSON-RPC 2.0, with three limits: they go one at a time, with no batches; their `id` is a whole number, never a text; and parameters go by name, never by position. The `sdk/` already writes them so.
