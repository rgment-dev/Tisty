# Pull requests

A plugin for [Tisty](https://www.tisty.app/) that adds a task for each open pull
request on GitHub that has the label you choose.

It checks one repository every 15 minutes, up to the 100 pull requests that
changed last. Each pull request makes one task, even after you complete or delete
it. The plugin includes no libraries.

## Use it

In **Settings › Plugins**, open the settings of the plugin and add:

- **Repository**, as `owner/name`.
- **Label**, exactly as it is on GitHub.
- **GitHub token**: a
  [fine-grained token](https://github.com/settings/personal-access-tokens) for
  that repository, with read-only access to **Pull requests**.
- **List**, if you want the tasks in one.

Its view says how the last check went and, if something failed, what to do.

## Your token

The plugin never reads the token. Tisty keeps it, and sends it only to
`api.github.com`, the only site the plugin connects to.

## How it works

| File | What it shows |
| :-- | :-- |
| `manifest.json` | The settings, with a `secret` and a `list`, and `awake` |
| `src/index.ts` | A page that stays open and checks every 15 minutes |
| `src/api/github.ts` | `network.fetch` with a token the code never sees |
| `src/api/tisty.ts` | `source`, so that a pull request makes one task |
| `src/api/tisty.ts` | `watch`, so that the view hears how each check went |
| `src/core/state.ts` | When to check again after each error |

## Develop

Requires [Node.js](https://nodejs.org) 22.18 or later, and Edge or Chrome for the
tests, which use a simulated GitHub.

```sh
npm install
npm run build    # builds the plugin in package/
npm run check    # runs the tests and every check of the directory
npm run update   # brings the latest sdk/
```

To see it in Tisty 1.62 or later, open **Settings › Plugins**, turn on **Allow
community plugins**, press **Install it from its folder** and choose `package/`.

## Learn more

- [Create your first plugin](https://plugins.tisty.app/first-plugin)
- [API reference](https://plugins.tisty.app/api)
- [Publish it](https://plugins.tisty.app/prepare)

## Licence

[MIT](LICENSE), `sdk/` included.
