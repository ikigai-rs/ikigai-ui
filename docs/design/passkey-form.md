# A form submission confirmed by a passkey (ledger #5654)

A write that a person confirms with a passkey, one assertion per write. ikigai-ui draws the
form and its shell script asks the browser for the assertion. **ikigai-ui never verifies
anything.** The host verifies the assertion (the published crate `ikigai-passkey` does it) and
decides whether to allow the write. The shell never decides that a write is allowed.

## Declaring it

A `form` node carries `confirm`: the path that issues a challenge. It must be a path on the
page's own origin: one `/`, not followed by a second `/` or a `\`, with no whitespace. The model
refuses anything else (`model::is_same_origin_path`), and so does the shell when the page runs.
A confirmed form must name its `action`, and it must be a path on the page's own origin by the
same rule; the model refuses it otherwise, when the config is read. A confirmed form is a write:
method `post`, verb `sink`.

```json
{ "kind": "form",
  "properties": { "label": "Host name", "action": "/settings/host-name", "method": "post",
                  "confirm": "/passkey/challenge" },
  "children": [
    { "kind": "field", "properties": { "label": "Name", "name": "name" } },
    { "kind": "field", "properties": { "label": "Version", "name": "if-match",
                                       "input": "hidden", "value": "\"v1\"" } },
    { "kind": "button", "properties": { "label": "Save" } } ] }
```

The html face draws it as a plain `<form method="post">` marked `data-ui-passkey="{confirm}"`,
with no htmx attributes, and with a sentence in its text: saving asks for the person's passkey,
only the page's script can ask for one, and with script turned off saving is refused. A form
without `confirm` is drawn exactly as before.

## What the shell sends

Every value below is **base64url without padding** (RFC 4648 §5, no `=`), except the form's
own fields, which are sent as the form would submit them
(`application/x-www-form-urlencoded`).

**Step 1: the challenge.** On submit the shell reads the form's fields once (with the pressed
button's name and value) and POSTs them to the `confirm` path, with
`Accept: application/json` and same-origin credentials, followed by one more field:

| Field | Value |
|---|---|
| `passkey-action` | the form's action path (with its query, if any), as the shell will post to it |

The host computes the challenge's digest over `passkey-action` and the fields (which carry the
`If-Match` value), so a challenge is bound to the address written. The host answers `200` with
WebAuthn request options as JSON (`PublicKeyCredentialRequestOptionsJSON`), either bare or under
`publicKey`:

| Member | Encoding |
|---|---|
| `challenge` (required) | base64url without padding |
| `allowCredentials[].id` | base64url without padding |
| `rpId`, `userVerification`, `timeout` (ms; two minutes when absent), `allowCredentials[].transports` | as WebAuthn says |

Any other answer ends the save, and the shell says so.

**Step 2: the submission.** The shell passes the options to `navigator.credentials.get`, then
POSTs to the form's `action`, once, the **same** form fields it sent in step 1 (without
`passkey-action`: the address is the request's own), followed by:

| Field | Value |
|---|---|
| `passkey-id` | the credential's raw id |
| `passkey-client-data` | `clientDataJSON` |
| `passkey-authenticator-data` | `authenticatorData` |
| `passkey-signature` | `signature` |
| `passkey-user-handle` | `userHandle`, empty when the authenticator gave none |

Field names starting with `passkey-` are kept for these and for `passkey-action`. The shell refuses to send a form that
has one, and it refuses a form with a file field.

## What a host must do

- Issue a challenge that is bound to the request. In the accepted design it is the digest of
  the request: the name being written, the new bytes, and the `If-Match` value. Keep each
  challenge for **two minutes** and accept it **once**.
- Refuse (`403`) a submission:
  - **without an assertion**, which is what a browser with script off sends;
  - with a challenge it did not issue, one already **used**, or one that has **expired**;
  - whose fields **differ** from the ones the challenge was issued for;
  - that arrives at an address other than the challenge's `passkey-action`;
  - whose assertion does not verify for a credential of the person.
- Answer `409` for a conflicting write and `412` when `If-Match` no longer holds. The shell says
  each in its own words, unless the answer speaks (below).
- The host **must not answer either step with a redirect**. The shell follows none
  (`redirect: "manual"`): a redirect is its own ending. At the first step nothing was saved, and
  the person may need to sign in again. At the second, nothing was confirmed as saved: the shell
  says so, that the person may need to sign in again, and to reload the page to check. A `307` or
  `308` elsewhere never receives the body, so the assertion is never sent twice.
- On success, answer `2xx` HTML. On a refusal (`4xx`), the answer may be HTML too, and it is read
  the same way. A `[data-ui-said]` element's text is said in `#status` in place of the built-in
  sentence ("Saved." on success). An element in the answer with the form's own `id`, itself a
  `form[data-ui-passkey]`, replaces the form, so a new `If-Match` value can arrive with it. For a
  `409` or `412` this is how the accepted design shows both versions and offers "Use my version":
  the replacement carries the latest version beside the person's and a new `If-Match`, and its
  button is the next save, confirmed by a new assertion. A replacement
  **must carry what the person entered**: the shell does not copy values into it. Without either element, the shell
  says its built-in sentence and leaves the form as it is, filled in.

## When it is not known whether a save happened

Once the assertion has been sent, a lost connection, a `5xx` answer, or an answer whose body
breaks off does not say whether the host saved. The shell then says "It is not known whether
this was saved", with the reason, and to reload the page to check. "Nothing was saved" is said
only for what fails before the submission is sent, and for a `4xx` refusal.

### A resend by the browser itself

The shell sends the submission once. But when a connection drops before any byte of the answer
arrives, the browser's own network stack may send the same request again on a new connection,
assertion included; Chromium does (seen in CI: `axe/passkey.spec.mjs`, "a lost connection", the
host received three bodies for one request). No `fetch` option turns this off. A host must therefore apply a write **at most once** per
challenge, taking the challenge as it is read, atomically; the single-use challenge already makes
the resend unable to write twice.

**Open, for the design's owner:** when the first request was accepted and only its answer was
lost, the resend meets a used challenge and, under the rule above, gets a `403`. The browser hands
that answer to the page, which then says "Nothing was saved" about a write that was saved. The
proposal: a host answers a resend of a submission it already accepted (the same challenge and the
same bytes, within the two minutes) with the answer it gave the first time, applying nothing
again; any other use of a used challenge is refused. This PR does not make that change: the stub
hosts still refuse every used challenge, as the accepted design says.

## The rest of the page after a save

An ordinary ui form (`assets/template/kind/form.html`) is posted by htmx, which swaps the form
for its re-rendered self (`hx-target="this"`, `hx-swap="outerHTML"`); other parts of the page
come to show the new state through the door's push stream (shell rule 5): a host that writes
announces a `cut` for the written paths, and every live view that declared one of them
(`data-ui-push`) refetches. A confirmed form does the same: its answer's replacement is its
re-rendered self, and the push stream does not depend on which script sent the write, so a host
that announces its writes updates the rest of the page for this form too.

What is missing: this form is not sent by htmx, so it fires no `htmx:*` events, and a host that
updates other parts of the page from a form's answer with `hx-swap-oob` or an `HX-Trigger`
header gets nothing from this form: the shell reads only `[data-ui-said]` and the form's own
replacement. A host without the push stream must reload the page to show the new state
elsewhere.

`tests/passkey_form.rs` holds a small stub host that follows this contract, with a test for each
refusal. `axe/passkey.spec.mjs` runs the shell against a stub host in Chromium with a virtual
authenticator.

## What the shell promises

- **The fields are fixed at the press.** If a value changes while the browser's passkey dialog
  is open, the shell sends nothing and says that the form changed.
- **One submission.** A second press while a save is pending starts nothing. The assertion is
  never stored, logged, put in an address, or sent twice. A retry asks for a new one. This form
  is never part of the shell's automatic resend, which sends GETs again and only htmx's.
- **Same origin only**, for the challenge path and for the action.
- **Every ending is said once in `#status`**, prefixed with the form's name, and the form stays
  filled in. Focus returns to the submit button. The endings are: canceled (or no passkey
  chosen), timed out, no passkey available, no WebAuthn, not a secure context, the challenge
  refused, the submission refused (403, 409, 412, any other 4xx), a redirect at either step,
  the site not reached before the submission, not known whether it was saved (the connection
  lost after it was sent, a 5xx, or an answer that broke off), and the form changed. ACCESSIBILITY.md lists the sentences.

Browsers report "canceled", "no passkey on this device", and a prompt opened while the window
did not have focus as the same error (`NotAllowedError`) in most cases, so that sentence covers
them (ikigai-gonk's sign-in page reads the error the same way). A `NotAllowedError` that
arrives at the options' timeout is reported as timed out.

## The host's fetch transport

The shell sends both requests through `window.ikigaiUiFetch` when a host sets it (shell rule
14), like every request the shell owns. A host that sets it must not retry the second request.
