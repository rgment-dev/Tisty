# create-tisty-plugin

Creates a plugin for [Tisty](https://www.tisty.app/) from a template that builds
and passes every check.

```sh
npm create tisty-plugin@latest my-plugin
```

It asks for the name of the plugin, the author and your GitHub user. It writes
that folder and nothing else.

Version 1.1.0 starts plugins for the API 1.1, which need Tisty 1.62 or later:

- **While Tisty 1.62 is a candidate,** use `tisty-plugin@next`. `@latest` still
  gives version 1.0.0, for the API 1.0.
- **For Tisty 1.61,** use `tisty-plugin@1.0.0`.

To start from an example that connects to a site, with settings, a token and
work in the background, add `-- --example`. This one adds a task for each pull
request on GitHub with a label:

```sh
npm create tisty-plugin@latest my-plugin -- --example pull-requests
```

**Next:** follow the [guide](https://plugins.tisty.app/first-plugin) to
build the plugin, install it in Tisty and change it.

Requires Node.js 22.18 or later. [MIT](LICENSE).
