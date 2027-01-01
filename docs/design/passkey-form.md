# A form submission confirmed by a passkey (ledger #5654)

A write that a person confirms with a passkey, one assertion per write. ikigai-ui draws the
form and its shell script asks the browser for the assertion. **ikigai-ui never verifies
anything.** The host verifies the assertion (the published crate `ikigai-passkey` does it) and
decides whether to allow the write. The shell never decides that a write is allowed.

## Declaring it

A `form` node carries `confirm`: the path that issues a challenge. It must be a path on the
page's own origin: one `/`, not followed by a second `/` or a `\`, with no whitespace. The model
refuses anything else (`model::is_same_origin_path`), and so does the shell when the page runs.
The form's `action` must also be on the page's own origin. A confirmed form is a write: method
`post`, verb `sink`.

```json
{ "type": "form", "label": "Host name", "action": "/settings/host-name", "method": "post",
  "confirm": "/passkey/challenge",
  "children": [ { "type": "field", "label": "Name", "name": "name" },
                { "type": "field", "label": "Version", "name": "if-match", "input": "hidden",
                  "value": "\"v1\"" },
                { "type": "button", "label": "Save" } ] }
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
`Accept: application/json` and same-origin credentials. The host answers `200` with
WebAuthn request options as JSON (`PublicKeyCredentialRequestOptionsJSON`), either bare or under
`publicKey`:

| Member | Encoding |
|---|---|
| `challenge` (required) | base64url without padding |
| `allowCredentials[].id` | base64url without padding |
| `rpId`, `userVerification`, `timeout` (ms; two minutes when absent), `allowCredentials[].transports` | as WebAuthn says |

Any other answer ends the save, and the shell says so.

**Step 2: the submission.** The shell passes the options to `navigator.credentials.get`, then
POSTs to the form's `action`, once, the **same** fields it sent in step 1, followed by:

| Field | Value |
|---|---|
| `passkey-id` | the credential's raw id |
| `passkey-client-data` | `clientDataJSON` |
| `passkey-authenticator-data` | `authenticatorData` |
| `passkey-signature` | `signature` |
| `passkey-user-handle` | `userHandle`, empty when the authenticator gave none |

Field names starting with `passkey-` are kept for these. The shell refuses to send a form that
has one, and it refuses a form with a file field.

## What a host must do

- Issue a challenge that is bound to the request. In the accepted design it is the digest of
  the request: the name being written, the new bytes, and the `If-Match` value. Keep each
  challenge for **two minutes** and accept it **once**.
- Refuse (`403`) a submission:
  - **without an assertion**, which is what a browser with script off sends;
  - with a challenge it did not issue, one already **used**, or one that has **expired**;
  - whose fields **differ** from the ones the challenge was issued for;
  - whose assertion does not verify for a credential of the person.
- Answer `409` for a conflicting write and `412` when `If-Match` no longer holds. The shell says
  each in its own words.
- On success, answer `2xx` HTML. A `[data-ui-said]` element's text is said in `#status`;
  otherwise the shell says "Saved.". An element in the answer with the form's own `id`, itself a
  `form[data-ui-passkey]`, replaces the form, so a new `If-Match` value can arrive with it.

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
  refused, the submission refused (403, 409, 412, any other status), the site not reached, and
  the form changed. ACCESSIBILITY.md lists the sentences.

Browsers report "canceled", "no passkey on this device", and a prompt opened while the window
did not have focus as the same error (`NotAllowedError`) in most cases, so that sentence covers
them (ikigai-gonk's sign-in page reads the error the same way). A `NotAllowedError` that
arrives at the options' timeout is reported as timed out.

## The host's fetch transport

The shell sends both requests through `window.ikigaiUiFetch` when a host sets it (shell rule
14), like every request the shell owns. A host that sets it must not retry the second request.
