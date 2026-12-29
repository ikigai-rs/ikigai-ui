# The demo's screens as model JSON

Written by `demo/tests/model_files.rs` (ledger #5396), which fails when a file here is stale,
missing or no longer written. Rewrite them with:

```sh
BLESS=1 cargo test -p ikigai-ui-demo --test model_files
```

Copy them by path, at an ikigai-ui commit you name, so every face is tested on the same input.

| Path | What it is |
|---|---|
| `{screen}.json` | The screen as compiled, `urn:iki:ui:screen:name:{screen}`: references and custom elements still in it, before any face composes or projects it |
| `emacs/{screen}.json` | What the `emacs` face hands its renderer, `urn:iki:ui:face:target:emacs:screen:{screen}`, read by a visitor who holds no grant to read the inbox: references resolved or withheld, elements expanded, every kind one that `assets/target/emacs.json` renders |

The screens are `gallery` (every kind), `elements` (the custom elements), `contact` (a form
generated from a contract, and a withheld reference), `preferences` (the preferences form) and
`write` (the contact form in short names, with an example element). Each file is the model's
JSON, `application/vnd.ikigai.ui+json`: `kind`, `properties`, `children`, and `replacement`
and `hint` where present.

`assets/target/emacs.json` is the descriptor the Emacs renderer is to be held to; copy it at the
same commit as these files. Its `status` is `released`: tests on ikigai-emacs main hold the renderer to its copied descriptor and screens.
