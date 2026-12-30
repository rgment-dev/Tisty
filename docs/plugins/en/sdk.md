# SDK

The SDK is the folder `sdk/` of the template. It holds the functions to communicate with Tisty, build the interface and test the plugin. It is not modified: it is updated with `npm run update`.

## Files

| File | Content |
| :-- | :-- |
| `bridge.ts` | Calls, commands, events and errors |
| `draw.ts` | Creating and updating the interface |
| `live.ts` | Reading something and hearing of its changes |
| `draft.ts` | Keeping what the person writes until it is saved |
| `keys.ts` | Keyboard on Windows and macOS |
| `line.ts` | Order and repetition of asynchronous work |
| `look.css`, `look.ts` | Tisty's styles and colours |
| `words.css` | The look of what `docs.draw` returns |
| `api.d.ts` | Types of the API and of the manifest |
| `rules.json` | Permissions, limits, categories and licences |
| `simulated.mjs` | The simulated Tisty of the tests |
| `check.mjs` | What `npm run check` runs |

## bridge.ts

| Function | Description |
| :-- | :-- |
| `call(method, parameters)` | Makes a call to Tisty. Returns the answer or throws `Refused`. |
| `hello` | Promise with the initial data: the authorized permissions, the language, the colours and which part of the plugin was opened. |
| `onCommands(functions)` | Registers one function for each command of the manifest. |
| `onAsked(method, function)` | Registers the response to an event or a request from Tisty. |
| `Refused` | Error of a refused call. `why` gives the reason and `data`, the details. |
| `saidOf(error, texts)` | Returns the text of the error for the person. `texts` lets you replace it for some reasons. |
| `decline(reason)` | Refuses a request from Tisty with `busy`, `full`, `too-big`, `unfit` or `absent`. |
| `unminded(promise)` | Ignores the error of a call and leaves it in the console. |

## live.ts

Since the API 1.1.

| Function | Description |
| :-- | :-- |
| `watch(method, parameters, function)` | Makes a call that only reads and passes its answer to `function`, now and each time it changes. It returns the function that stops it. |

```ts
const stop = await watch("tasks.list", {}, (value) => {
  if (value) show(value.items);
  else showError();
});
```

- It asks for the permission of the call it reads with, and no other.
- `function` receives the whole answer each time, with every page of a list.
- It receives `null` when that can no longer be read. Keep what was already shown and offer to try again.
- Closing the page also stops it.

## draft.ts

Since the API 1.1.

`draftFor(place, { whenClosed })` returns the draft of what the person writes for a document, an entry, an entry that does not exist yet or the open block. Tisty keeps it, so closing the page loses nothing. It requires `docs.add` or `docs.write`. The open block, `draftFor({ block: "open" })`, requires `blocks.write`.

| Function | Description |
| :-- | :-- |
| `draft.left()` | Returns the text left without saving the last time, or `null`. |
| `draft.hold(text, print)` | Gives Tisty everything written so far. `print` identifies what was there when the person began, if there was anything. |
| `draft.drop()` | Discards the draft. |
| `saveDraft(draft)` | Saves the draft. Returns `null` if there was nothing to save. |

`whenClosed` says what Tisty does with the draft when the page closes:

| Value | What it does |
| :-- | :-- |
| `save` | Saves it if it clashes with nothing, and keeps it otherwise. This is the default. |
| `keep` | Keeps it without asking. |
| `ask` | Keeps it, and the window of a block asks the person before it closes. |

## draw.ts

| Function | Description |
| :-- | :-- |
| `made(tag, properties, …children)` | Creates an HTML element. |
| `drawn(tag, attributes, …children)` | Creates an SVG element. |
| `icon(…strokes)` | Creates an icon as tall as the text next to it. |
| `searchField(properties)` | Creates a search field without autocorrection. |
| `say(element, text)` | Changes the text of an element. |
| `name(element, text)` | Sets the accessible name of an element with no text. |
| `place(container, elements)` | Places the elements in order and keeps the focus. Skips those that are `null`. |
| `each(key, create)` | Draws a list and keeps each element by its key. |
| `isPlacing()` | Says whether `place` is moving elements. Use it so as not to save on a `blur` caused by that move. |

## keys.ts

| Function | Description |
| :-- | :-- |
| `onMac()` | Says whether the system is macOS. |
| `modKey(event)` | Says whether `⌘` is pressed on macOS, or `Ctrl` on Windows. |
| `letterOf(event)` | Returns the letter of the key on any layout. |
| `isComposed(event)` | Says whether the person is composing a character. |

## line.ts

| Function | Description |
| :-- | :-- |
| `oneAtATime(function)` | Returns a version that does not run in parallel. If it is asked for again while it runs, it repeats once at the end. |

## simulated.mjs

| Function | Description |
| :-- | :-- |
| `tisty(t, options)` | Opens the built plugin in a simulated Tisty. The options are `answers`, `without`, `language` and `uses`. |
| `refuses(reason, data)` | Creates an answer that refuses the call. |
| `eventually(condition, text)` | Waits up to 5 seconds until the condition is met. |

[Tests](tests.md) explains how to use them.

## Commands

| Command | Description |
| :-- | :-- |
| `npm run build` | Builds the plugin in `package/`. |
| `npm test` | Runs the tests on the built plugin. |
| `npm run types` | Checks the types. |
| `npm run check` | Builds and checks everything the directory requires. |
| `npm run update` | Downloads the last published version of the SDK. |

## Structure of the project

| Folder of `src/` | Content | May use |
| :-- | :-- | :-- |
| `handlers/` | One function for each command or request from Tisty | `api/`, `core/`, `words/`, `sdk/` |
| `ui/` | The interface, with no calls to Tisty | `core/`, `words/`, `sdk/draw.ts`, `sdk/keys.ts` |
| `api/` | The calls to Tisty | `core/`, `sdk/` |
| `core/` | Your own logic, with no interface or calls | Libraries that compute |
| `words/` | The texts of each language | Nothing |

`npm run check` checks this structure. The HTML files and their `.ts` join all the parts.
