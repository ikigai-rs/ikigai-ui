# Changelog

## Unreleased

- Lens contexts (ledger #3943): a lensed view issued in a named context (`ikigai_ui::context`): an as-of instant, a narrowed principal (an attenuation of the viewer's own grant, never a wider one) and a corpus, turned into corridors by the host (`context::issue`, binding `urn:iki:ui:view-context:in-force`). A lens declares `as-of`, the variable its query binds to the instant; a lens that declares none, and the operations view, refuse an as-of context in words instead of showing the present. A region passes the context in force inside it. Outside a context nothing changes.
- Fix (ledger #4483): an html render no longer reads and composes its screen once per node. Each node's views read `urn:iki:ui:html:screen:{screen}:model:{node}`, a cacheable resource composed from its parent's, so a cacheable screen is read once per render. A workspace page reads the workspace's bare name once to learn its version and composes over the saved version (`…:version:{n}`, face name `workspace:…version:{n}:resource:{iri}`), so the kernel's cache answers the re-reads; the bare name stays uncacheable and an edit shows at once. A store that serves no saved versions is read at the bare name, as before. The HTML is byte for byte the same. The demo's saved versions and addable list answer cacheably.
- Workspace 4 (ledger #3953): the `collapse`, `expand`, `close` and `add` edits (`workspace::apply_with`, with the host's `addable` list at `{workspace}:addable`), maximize as `maximize={key}` in the address (never written), and their forms and links in each pane's "Pane" menu and the workspace's "Add pane" form. `apply` keeps its signature and refuses `add`.
- Workspace 7 (ledger #3956): keyboard movement between panes in `shell.js` (section 10): Alt+Shift+Arrow Right and Left move focus to the next and the previous shown pane's heading, wrapping; the "Panes" list says the keys. A tab no longer takes Alt-, Ctrl- or Meta-modified arrows. A person's keyboard and screen-reader pass is recorded in `ACCESSIBILITY.md` as Blocked until someone runs it.

## 0.6.1

- Optional inline arguments now refuse invalid values that previously selected a default. The refusal names the argument and explains the problem. No persisted state changes. The minimum ikigai-core version is now 0.4.3.
