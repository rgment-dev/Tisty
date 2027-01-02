# Open tasks

A plugin for [Tisty](https://www.tisty.app/) that shows the open tasks waiting
for you and for your agents, and can create a task to review them.

It reads your tasks and creates that one only when you ask for it. It sends
nothing out and includes no libraries.

## Develop

Requires [Node.js](https://nodejs.org) 22.18 or later, and Edge or Chrome for the
tests.

```sh
npm install
npm run build    # builds the plugin in package/
npm run check    # tests and checks; the directory looks at more when you send it
npm run update   # brings the latest sdk/
```

To see it in Tisty 1.62 or later, open **Settings › Plugins**, turn on **Allow
community plugins**, press **Install it from its folder** and choose `package/`.

## Learn more

- [Create your first plugin](https://plugins.tisty.app/first-plugin)
- [What a plugin can add](https://plugins.tisty.app/what-it-can-add)
- [API reference](https://plugins.tisty.app/api)
- [Publish it](https://plugins.tisty.app/prepare)

## Licence

[MIT](LICENSE), `sdk/` included.
