# Template tags

Tags are expanded in templates and chunks. Values are not reinterpreted as template code.

| Example | Meaning |
| --- | --- |
| `[[*id]]`, `[[*pagetitle]]`, `[[*url]]`, `[[*lang]]` | Document attributes |
| `[[*heading]]` | Custom field, falling back to the page title |
| `[[*price]]` | Page field or template variable |
| `[[*content]]` | Sanitized formatted body |
| `[[++site_name]]` | Site setting |
| `[[~2]]` | Address of a published resource |
| `[[Account]]` | Link to visitor sign-in and sign-out at /account |
| `[[Menu]]`, `[[Languages]]` | Links in the current context or translation group |
| `[[$Header]]` | Reusable chunk, up to 12 nesting levels |
| `[[@Stamp]]` | Installed extension snippet |

Pass literal arguments to chunks and extensions:

```text
[[$Card? &label=`New` &category=`Books`]]
[[@Stamp? &label=`New`]]
```

In Card, use `[[+label:upper]]` and `[[+category]]`. Extension snippets receive their arguments as a separate object. Parameters do not support nested tag evaluation.

```text
[[*subtitle:trim:default=`Untitled`]]
[[*category:eq=`news`:then=`Updates`:else=`Archive`]]
[[*heading:replace=`Old==New`:limit=`40`]]
[[++site_name:upper:append=`!`]]
```

Scalar modifiers: upper, lowercase, trim, length, limit, default, empty, notempty, prepend, append, replace, eq, ne, contains, then, else. Scalar output is escaped once. Escaping does not make arbitrary values safe in executable code or URLs. A leading ! is accepted for legacy spelling but does not bypass page caching.

Existing inline Rhai snippets and final-page plugins remain supported for older snapshots. A snippet such as `[[Greeting]]` returns text; a plugin receives and returns html. Their variables include title, lang, url and id. Use [packages](extensions.md) for new extensions.
