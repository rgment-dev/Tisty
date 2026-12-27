# create-tisty-plugin

Creates a plugin for [Tisty](https://www.tisty.app/) from a template that builds
and passes every check.

```sh
npm create tisty-plugin my-plugin
```

It asks for the name of the plugin, the author and your GitHub user. It writes
that folder and nothing else.

To start from an example that connects to a site, with settings, a token and
work in the background, add `--example`. This one adds a task for each pull
request on GitHub with a label:

```sh
npm create tisty-plugin my-plugin -- --example pull-requests
```

**Next:** follow the [guide](https://plugins.tisty.app/first-plugin) to
build the plugin, install it in Tisty and change it.

If npm does not find the package, it is not published yet. The first step of the
guide runs it from Tisty's repository instead.

Requires Node.js 22.18 or later. [MIT](LICENSE).
