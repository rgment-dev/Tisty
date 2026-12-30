# Changing the plugin API

For whoever adds or changes what a plugin may ask of Tisty. To write a plugin,
read [the guide for authors](https://plugins.tisty.app/) instead.

The API belongs to the person who installs plugins. It is general, so an author
can make something nobody here thought of, and it is safe because each piece has
its own permission and the person gives it knowing what it does.

## Where it lives

| What | Where |
| :-- | :-- |
| Permissions and their risk | `crates/tisty-plugin/src/permission.rs`, or the family of the call |
| Each call: arguments, answer, text and examples | `crates/tisty-plugin/src/calls/` |
| The families of the next minor | `crates/tisty-plugin/src/family/making.rs` |
| Who answers it in Rust | `app/src-tauri/src/plugin_*.rs` and `app/src-tauri/src/plugin_next/` |
| Who answers it in the window | `app/src/plugins/` and `app/src/plugins/next/` |
| What the person reads | `locales/<lang>/app/plugins.json` |
| The contract, written by `scripts/plugin-kit.mjs` | `packages/tisty-api/contract/openrpc.json` |

## The standard

The contract is [OpenRPC](https://spec.open-rpc.org/) with JSON Schema, and
Tisty writes it from the Rust types. Nobody edits it by hand.

- Calls are named `family.verb`, and take their arguments by name.
- Each has a summary, a description, an example and every refusal it may answer.
- What OpenRPC has no word for starts with `x-tisty-`: the permissions, the
  limits, the version a call came in and whether it asks the person.
- Versions follow [SemVer](https://semver.org/). Within 1.x a published call is
  neither taken away nor narrowed.

## Adding a call

1. Open an issue that says what a person will be able to do with it, and with
   which plugins. A call that serves a single plugin is not general yet.
2. Declare it in its family with `reads`, `writes`, `asks` or `hears`, and the
   permission that opens it. If only part of the answer needs another, say so
   with `may`.
3. Write its text, its refusals and an example.
4. Answer it, and judge the permission in Rust even when the window answers.
   What the window decides alone, a page could get around.
5. If it brings a permission, write its sentence in every language.
6. Run `node scripts/plugin-kit.mjs`, and commit what it writes.
7. Test that it works with its permission, and that it is shut with every other.
8. Open the pull request with
   [its template](../.github/PULL_REQUEST_TEMPLATE/plugin-api.md).

## Choosing the permission and its risk

Use one that exists only if its sentence already tells the person what the call
does. If it does not, the call needs its own.

| Risk | When |
| :-- | :-- |
| Minimal | It stays in Tisty and shows or keeps little: the plugin's own data, a view |
| Medium | It changes something in Tisty that can be undone, or tells more of the person |
| Risky | It takes something out of Tisty, reads what is private or brings files in |
| Critical | It acts outside Tisty: it runs something, or writes where other programs read |

When in doubt, take the higher one. If a mistake cannot be undone, or could tell
others something private, the permission is also **delicate**: `optional_only`,
so it is never asked for on installing.

## The rules

Each has a number that is never used again. «A person» means no check can see
it, so whoever reviews has to look.

| Rule | Why | What watches it |
| :-- | :-- | :-- |
| **A1.** Every call says what permission opens it. One that needs none says why | The person cannot refuse what nobody asks them for | A person |
| **A2.** The sentence of a permission tells all that it gives | A yes is only to what was read | A person |
| **A3.** Nothing protects the person less without a written reason and the maintainer's yes | It would change what they already agreed to | A person |
| **A4.** Every permission has its sentence in every language, and one that changes is agreed as A3 says | It is what the person reads before the yes | `pluginPermissionWords.test.ts` for each having one; a person for what it says |
| **A5.** Rust judges the permission, whoever answers | A page can call anything | `plugin_next_test.rs`, for the next minor |
| **A6.** Tisty's own plugins ask as any other does | What only they could do would not be an API | `officials-by-name.mjs` |
| **A7.** Without one permission a plugin loses that part and nothing else | A no must not cost the person the whole plugin | `family_test.rs` |
| **A8.** Within 1.x no published call is taken away or narrowed | Plugins people use would stop working | `plugin-contract-version.mjs` |
| **A9.** The contract is valid OpenRPC and is written from the code | What is told and what is done would drift apart | `plugin-kit.mjs --check` |
| **A10.** What is shut to every plugin stays shut: Tisty's folders, and where keys are kept | The harm is whole and silent | `closed_test.rs`, `targets_test.rs` |
| **A11.** A delicate permission is never asked for on installing | It needs its own moment | `family_test.rs` |
| **A12.** An old yes does not grow. More reach comes with another permission | The person agreed to what there was | A person |
| **A13.** What an answer brings for the first time fits the permission that opens it | It would tell more than was agreed | A person |
| **A14.** No call answers for the person, nor covers what Tisty asks them | The yes would not be theirs | A person |

### Changing the rules

- **Adding one:** an issue with the harm it avoids and an example. It takes the
  next number and, if it can be checked, comes with its check.
- **Changing or removing one:** an issue that says who is less protected and why
  it is worth it. The number of one that is removed stays retired.
- The maintainer decides both, in a pull request that does only that.

## When something protects less

It can be right: a plugin may ask once instead of each time because the person
now reads the whole script first. It has to be said, never slipped in.

Say it in the pull request, under «What protects them less»: what goes down, why,
and the day it was decided. The maintainer agrees to it before it is merged.
Whoever reviews looks for:

- a call that opens with less, that asks the person less or that Rust no longer
  judges;
- a permission that goes down in risk or reaches further;
- a place that was shut and opens;
- a plugin of Tisty's own that is treated apart in one more place;
- another sentence where the person reads what they agree to;
- a call under a permission whose sentence does not tell what it does;
- an answer that brings something new under the same permission;
- code that does less than the contract says.
