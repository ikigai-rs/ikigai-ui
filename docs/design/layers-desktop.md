# Design: the layers desktop application

Status: **design spike, ledger #5206; not built.** This document changes no code. It adds one
test, `apps/reader/tests/privacy.rs`, which pins a fact section 9 relies on.

A desktop application a person installs to take part in layers: read channels, write entries,
follow feeds, and offer and take work in tuplespaces, on one or more layer hosts. It is the
second adopter of the decided ui-config design (`docs/design/ui-config.md:167-169`). It exists
to find what those principles get wrong before larger hosts adopt them, so section 13 is the
main output.

How citations read:

- `README:N` is the ikigai-layers 0.13.0 README, the release `apps/reader/Cargo.toml:26`
  depends on, as published on crates.io. `README 0.14.1:N` is the ikigai-layers README on its
  `main` branch, version 0.14.1 (`Cargo.toml`), read on 2026-12-23. Where the two differ, Desk
  targets 0.14.1 and section 7.1 says how it reads an older host.
- `client README:N` is ikigai-layers-client's README on its `main` branch, and `client
  onboard.py:N` is its `src/ikigai_layers_client/onboard.py`. `gonk onboard.rs:N` is
  ikigai-gonk's `src/onboard.rs` on its `main` branch. All three are public and were read on
  2026-12-23.
- `README.md:N` is this repository's README.
- `ikigai-web 0.7.0 (crate) README:N` and `ikigai-web 0.7.0 (crate) src/…:N` are the crate
  `ikigai-web` 0.7.0 as published on crates.io, the inbound-HTTP library the demo host depends on
  (`demo/Cargo.toml:31`; its source lives in the ikigai-cli workspace under `crates/ikigai-web`).
  It is not the repository `ikigai-rs/ikigai-web`, which is a separate stand-alone server whose
  crate is `ikigai-web-server`; this document cites nothing from that one.
- `ikigai-secret README:N` is ikigai-secret 0.6.0's README. `ikigai-quic` citations are
  ikigai-quic 0.8.1.
- `enroll.shapes.ttl` and `enroll.toml` are in ikigai-layers 0.13.0's `onboard/layers/`.
- Unqualified `lib.rs` and `main.rs` are `apps/reader/src/`.
- "ui-config" is `docs/design/ui-config.md` in this repository.

The working name in this document is **Desk** (`ikigai-desk`), and the application's own names
use the prefix `urn:iki:desk:`. Both are still a decision (decision 2): the name is a working
name only.

Only merged work in this repository is described as built. Anything that exists only in an
open pull request (ikigai-ui PR 119's accessibility-preferences design, PR 120's setting
stack) or is an open decision of ikigai-runtime PR 32's trust-set design is named as such and
is never assumed here.

## 0. The problem

A person who takes part in layers today does so through a command line (`ikigai -c 'sink
urn:layer:talk:say'`, README:669-678), through an agent's tool list (README:35-37), or through
`ikigai-reader`, which only reads public feeds on a local host (`apps/reader/src/main.rs:1-2`).
None of these lets a person who does not use a terminal read a channel, write an entry, take
an offer or follow several hosts in one window. Such a person also needs to see who said what,
on which host, and must never be shown one host's content as another's.

The application must do this without its own authority. Every grant comes from a layer host's
door, minted per client certificate (README:537-541). The application adds nothing a host did
not grant, and its own kernel only narrows what a person or an agent may do with what the host
granted.

## 1. What is kept from `apps/reader`, what changes, what is new

`ikigai-reader` (ledger #3524) is about 700 lines (`apps/reader/src/lib.rs`).

| Part | Today | In Desk |
|---|---|---|
| Screens are outlines over the app's own resources, drawn by both faces | `apps/reader/src/lib.rs:1-4`; `screens/feeds.outline:1-4` | **Kept.** Every screen stays an outline or s-expression over the app's names. |
| The app is a stranger with its own certificate | `lib.rs:15-18`, `lib.rs:96-170` | **Kept**, as one certificate per host (section 8, decision 7). |
| Key file `client.key`, mode 0600, in `~/.config/ikigai-reader` | `lib.rs:107-113`, `lib.rs:127-145` | **Changes.** The private key moves into the platform keystore through ikigai-secret. Where there is none, it goes to an age-sealed store (section 8). |
| Key algorithm Ed25519 | `lib.rs:135` | **Changes, pending a check.** ikigai-quic's `KeyAlgorithm` names ECDSA P-256 and P-384 only (ikigai-quic 0.8.1 `src/lib.rs:94-100`; ikigai-quic README:30-35). See decision 8. |
| Open join, one `onb:JoinRequest` naming every public feed | `lib.rs:323-351` | **Kept**, per host, and offered per feed instead of all at once (section 4.3). |
| `Descriptor` reads `join` and `public_layers` and drops the rest | `lib.rs:47-94` | **Changes.** Desk also reads `door` and `server_cert.sha256` (README:662-667), because it must connect and pin the server's certificate. |
| `Door` trait, one method | `lib.rs:189-194` | **Kept.** It is the seam the README's participant uses too (README:1182-1184). |
| `LocalDoor` only (a host in the process) | `lib.rs:196-247`, `main.rs:1-2` | **Kept for tests.** **New:** a QUIC door over `ikigai_quic::connect` (ikigai-quic 0.8.1 `src/lib.rs:1462`). |
| Entries read whole and sorted in memory | `lib.rs:353-388` | **Changes.** Paged with `after=` and `limit=` (README:84-94, 918-926), the newest first screen read with `last=N` on a 0.14 host, every page followed past `layers:continueAfter` (section 7.1), and refetched on feed events (section 7). |
| Markdown read into text kinds, raw HTML dropped, `https:` links only | `lib.rs:408-506` | **Kept as is.** It already keeps a host's markup out of the faces. |
| Entry text in memory only | `lib.rs:17-18`; pinned by `tests/privacy.rs` | **Kept**, and extended to drafts and caches (section 9). |
| The app's own kernel capability is `Capability::root()` | `lib.rs:699-702` (its doc comment says "attenuated to nothing it writes"; the code does not do that) | **Changes.** A person's capability and an agent's are named and narrowed (section 2.4). |
| One hard-coded screen per feed and entry (`format!` of outline text) | `lib.rs:665-692` | **Changes.** Screens come from the arrangement, and per-layer screens are generated from the layer's definition and shapes (section 6). |
| Reads public feeds only | `lib.rs:318-321` | **New:** channels, tuplespaces, writing, enrollment by invite, several hosts, live updates, arrangements, settings, an agent face. |

## 2. The resource map

### 2.1 The host's names (read over the wire, never redefined)

Desk invents none of these. It reads them through a host's door under that host's grant. The
table names each one, the verb Desk uses, the host's capability, and where the README says so.

| Host name | Verb | What Desk uses it for | Host capability | README |
|---|---|---|---|---|
| `/.well-known/ikigai/layers.json` | HTTPS GET | the door address, server certificate hash, join lobby and public feeds | none (public) | 652-667 |
| `urn:layer:{layer}` | Source | definition: label, model, `kind`, `entry_max`, `feed`, `public`, `types` | `urn:cap:layer:read:{layer}` | 43, 139-154, 233-238; JSON face 937-1000 |
| `urn:layer:{layer}:shapes` | Source | closed SHACL shapes: the entry form (section 6) | `read` | 44, 240-246 |
| `urn:layer:{layer}:context` | Source | the egress context: the JSON keys of an entry | `read` | 47 |
| `urn:layer:{layer}:scheme` | Source | a feed's concepts, for its filter | `read` | 46, 908-910 |
| `urn:layer:{layer}:entries` | Source | a page of entries, `after=` `limit=` `concept=`; on 0.14, `last=N` (alone) and a byte budget whose cut page names `layers:continueAfter` (section 7.1) | `read` | 49, 918-926; README 0.14.1:49, 96-168 |
| `urn:layer:{layer}:entry-metadata` | Source | counts and navigation without text | `urn:cap:layer:read-metadata:{layer}` | 50, 84-94 |
| `urn:layer:{layer}:entry:{id}` | Source | one entry (never changes) | `read` | 51 |
| `urn:layer:{layer}:say` | Sink | write one entry, with `idempotency-key=` | `urn:cap:layer:say:{layer}` | 48, 669-720 |
| `urn:layer:{layer}:tuples` | Sink / Source / Delete | `out`, `rd` (and `state=taken`), `take` with `lease=` | `out`, `read`, `take` | 54-56, 747-805 |
| `urn:layer:{layer}:receipt:{id}` | Source / Sink | a take's receipt; `settle=done` / `settle=renew` | `read`; the taker alone | 57, 807-855 |
| `urn:layers:feed` | Source | one wait over every layer the caller follows, `after=` `epoch=` `wait=` | `urn:cap:layer:feed:{each}` | 59, 727-745 |
| `urn:layers:me` | Source | who the door says Desk is, and its collaborations | `urn:cap:collab:read:*` | 65, 1292-1296 |
| `urn:collab:{name}` and `:participants` | Source | the collaborations Desk's grant names, and who is in them | `urn:cap:collab:read:{name}` | 66-67 |
| `urn:layer:join:say` (the descriptor's `join`) | Sink | an open join | lobby `say` | 487-541 |
| `urn:layer:{enroll lobby}:say` | Sink | an `onb:EnrollmentRequest` (invite) | lobby `say` | 371-384; `onboard/layers/enroll.shapes.ttl:10-25` |
| `urn:layer:{grants}:entries` | Source | the node's own `onb:Entitlement`, once applied | `read` on the grants layer | 385-395 |

Entries, tuples and receipts are the host's **atoms**: they are written once and never change
(README:24-25, 51, 57). The host stamps who wrote them, when, and their position in the feed
(README:20-23). Desk never sends those three stamps.

### 2.2 The application's own names

Set names are singular and type-first. Keys are named partitions. `{h}` is a host id that Desk
mints when the person adds a host (a ULID). It is never the host's address, so renaming or
moving a host does not rename the person's data. `{layer}` is the host's layer name (lowercase
`[a-z0-9-]`, at most 24 characters, README:75-77), so it is safe in an IRI.

| Set | Name | Kind | Holds / composes | Stored |
|---|---|---|---|---|
| hosts | `urn:iki:desk:host` | composition | each host the caller may see | no |
| a host | `urn:iki:desk:host:id:{h}` | **ATOM** | the person's label for it; descriptor URL (or none); door address; the pinned server certificate's PEM and its SHA-256; the enroll lobby and grants layer names; added at | config home, plain (no entry text, no secret) |
| an identity | `urn:iki:desk:identity:host:{h}` | **ATOM** | the certificate PEM, its fingerprint, and the ikigai-secret name of its key (`desk.host.{h}.tls`) | certificate in the config home; **key only in the keystore** |
| a host's grant | `urn:iki:desk:grant:host:{h}` | composition | `urn:layers:me` (for an enrolled participant) or the join's answer (README:530-535) | no (cached, section 14) |
| a host's layers | `urn:iki:desk:layer:host:{h}` | composition | every layer the grant names, each with `urn:layer:{layer}`'s definition | no |
| a layer | `urn:iki:desk:layer:host:{h}:name:{layer}` | composition | the host's `urn:layer:{layer}` plus what the caller may do on it (`read`, `say`, `out`, `take`) | no |
| an entry | `urn:iki:desk:entry:host:{h}:layer:{layer}:id:{id}` | composition | the host's `urn:layer:{layer}:entry:{id}`, as model nodes | **never** (memory only) |
| a page of entries | `urn:iki:desk:entry:host:{h}:layer:{layer}:after:{seq}` | composition | the host's `entries after={seq}` | never |
| a feed (subscription) | `urn:iki:desk:feed:host:{h}` | composition | the open wait on the host's `urn:layers:feed` | no |
| a cursor | `urn:iki:desk:cursor:host:{h}` | **ATOM** | the feed epoch and the last `seq` per layer | config home, plain (numbers only) |
| unread state | `urn:iki:desk:unread:host:{h}:layer:{layer}` | **ATOM** | the last `seq` the person opened, and the epoch | config home, plain (numbers only) |
| a tuple | `urn:iki:desk:tuple:host:{h}:layer:{layer}:subject:{s}` | composition | a pending tuple (`rd tuple=`) | never |
| an offer | `urn:iki:desk:offer:host:{h}:layer:{layer}:subject:{s}` | composition | a tuple typed `ik:Offer`, with whether the caller may take it | never |
| a receipt | `urn:iki:desk:receipt:host:{h}:layer:{layer}:id:{id}` | composition | the host's `urn:layer:{layer}:receipt:{id}` with lease state | never |
| my takes | `urn:iki:desk:take:host:{h}` | composition | receipts whose taker is the caller's principal, held leases first: this machine's only (section 12.1) | never |
| a draft | `urn:iki:desk:draft:host:{h}:layer:{layer}:id:{d}` | **ATOM** | an unsent entry or offer: its field values and its `idempotency-key` | **sealed** (age, key in the keystore), section 9 |
| a question | `urn:iki:desk:question:id:{q}` | **ATOM** | what an agent asks its person, and the answer (section 11) | memory only |
| a join | `urn:iki:desk:join:host:{h}` | Sink edge | posts one `onb:JoinRequest` to the host's lobby | no |
| an enrollment | `urn:iki:desk:enroll:host:{h}` | Sink edge, and Source of its state (waiting, approved, refused) | posts one `onb:EnrollmentRequest`; polls the grants layer (decision 9) | no |
| a send | `urn:iki:desk:send:host:{h}:layer:{layer}` | Sink edge | sends one draft (`draft={d}`) to the host's `say` or `tuples` | no |
| an agent | `urn:iki:desk:agent:id:{a}` | **ATOM** | an agent's name, its attenuated Desk capability, and when the person granted it | config home, plain (scopes only) |
| a loopback session | `urn:iki:desk:session:id:{s}` | **ATOM** | one browser session on the loopback HTML face (section 10, `## Tokens`) | memory only, hashed |
| arrangements | `urn:iki:ui:config` and `urn:iki:ui:config:name:{c}` | composition / data | ui-config §1 (`ui-config.md:30-45`) | shipped in the binary |
| an arrangement's screen | `urn:iki:ui:config:name:{c}:screen:name:{s}` | composition | ui-config §1 | shipped |
| a flow, its step | `urn:iki:ui:flow:name:{f}`, `…:step` | data / tiny function | ui-config §6 (`ui-config.md:110-126`) | shipped; step computed |
| a setting | `urn:iki:ui:setting:name:{name}` | setting | resolved through the stack (`ui-config.md:55-58`) | no |
| a preference | `urn:iki:ui:preference:person:{p}:name:{setting}` | **ATOM** | the person's own value | config home, plain; **never sent to a host** |
| a profile | `urn:iki:ui:profile:name:{profile}` | list | a named set of setting values | shipped, or the person's |

Atoms: host, identity, cursor, unread, draft, question, agent, session, preference. Everything a
person sees is composed from those and from the host's names.

**`{p}`, the person.** Desk has one person per operating-system account. What `{p}` is, is
decision 19: in open PR 120's design it is an IRI the caller acts as, so a bare `local` does not
fit. Whatever it is, `{p}` is never a host principal: a host's principal for Desk is opaque and
per host (README:313-317), and a preference must not link two hosts.

### 2.3 The kernel and its spaces

One kernel in the process, as the reader has (`apps/reader/src/main.rs:40-47`), in this order:

1. **The trusted path's space**: the keystore's unlock, consent to a join, the fingerprint screen, the invite id and pairing code form, the passphrase field, the changed-server-certificate question, the reader-identity import, and the answer form for an agent's question. It is sealed: no arrangement may name or replace these screens
   (`ui-config.md:62-64`).
2. **One door space per host**, `urn:iki:desk:*:host:{h}:*`. It answers only names keyed by its
   own `{h}` and reaches only its own host's door. Two hosts never share a space, a cache key or
   a connection.
3. **The app's own space**: hosts, drafts, unread state, questions, arrangements and settings.
4. `ikigai_ui::space()` and `ikigai_ui::screen::screens()`, as today (`main.rs:43-44`).

A **slot** (section 5) is a `region` node (`src/region.rs:1-18`) whose `allow` holds one host's
names only and whose `scopes` narrow to the viewer's capability. So a host's content composes
confined to its own names.

### 2.4 Capabilities each action declares and enforces

Two capabilities apply to every request. **The host's grant** is minted by the host's door for
the certificate on the connection, and the host enforces it. **The caller's Desk capability**
is the person's or an agent's, and Desk's kernel enforces it before any request leaves. The
narrower one decides. Desk's scopes:

| Action | Desk resource, verb | Desk capability declared | Host capability needed | Refusals |
|---|---|---|---|---|
| list hosts | `urn:iki:desk:host` Source | `urn:cap:desk:host:read` | none | — |
| add a host | `urn:iki:desk:host` Sink | `urn:cap:desk:host:write` (person only) | none | InvalidArgument (descriptor), Conflict (already added) |
| remove a host | `urn:iki:desk:host:id:{h}` Delete | `urn:cap:desk:host:write` + presence | none | NotFound |
| make an identity | `urn:iki:desk:identity:host:{h}` Sink | `urn:cap:desk:identity:write` (person only, trusted path) | none | Conflict (one exists) |
| read a layer, entry, page | `…:layer:…`, `…:entry:…` Source | `urn:cap:desk:read:host:{h}:layer:{layer}` | `urn:cap:layer:read:{layer}` | Denied, NotFound |
| write an entry | `urn:iki:desk:send:host:{h}:layer:{layer}` Sink `draft={d}` (its own edge, so the capability it declares is fixed: one verb on one name cannot declare `say` or `draft:write` by an argument) | `urn:cap:desk:say:host:{h}:layer:{layer}` | `urn:cap:layer:say:{layer}` (and a feed's publisher) | Denied, InvalidArgument (`content`), InvalidArgument (`idempotency-key`, the same key with other content) |
| save a draft | `urn:iki:desk:draft:…` Sink | `urn:cap:desk:draft:write:host:{h}` | none | InvalidArgument |
| drop an offer | `urn:iki:desk:offer:…` Sink | `urn:cap:desk:out:host:{h}:layer:{layer}` | `urn:cap:layer:out:{layer}` | Denied, InvalidArgument, Conflict (subject used) |
| take an offer | `urn:iki:desk:offer:…` Delete `lease=` | `urn:cap:desk:take:host:{h}:layer:{layer}` | `urn:cap:layer:take:{layer}` | Conflict (taken, naming who), Denied (addressed to another), InvalidArgument (`lease`) |
| settle, renew | `urn:iki:desk:receipt:…` Sink | `urn:cap:desk:take:host:{h}:layer:{layer}` | taker only | Conflict (lapsed, or another result) |
| follow | `urn:iki:desk:feed:host:{h}` Source | `urn:cap:desk:read:host:{h}:layer:*` | `urn:cap:layer:feed:{each}` | Conflict (epoch), Denied |
| open join | `urn:iki:desk:join:host:{h}` Sink | `urn:cap:desk:join` (person only) | lobby `say` | Denied (in the host's words), Unavailable (rate) |
| enroll by invite | `urn:iki:desk:enroll:host:{h}` Sink; its state by Source under `urn:cap:desk:enroll` | `urn:cap:desk:enroll` (person only) | lobby `say` | InvalidArgument, Unavailable |
| mark read | `urn:iki:desk:unread:…` Sink | `urn:cap:desk:unread:write:host:{h}` | none | — |
| ask the person | `urn:iki:desk:question` Sink | `urn:cap:desk:ask` (an agent's) | none | InvalidArgument (too long) |
| answer a question | `urn:iki:desk:question:id:{q}` Sink | person only, trusted path | none | NotFound, Conflict (answered) |
| set a preference | the preference resource, `{p}` per decision 19 | the person acting as `{p}`, as the preference resource rules (not a separate Desk scope; PR 120's open design) | none | InvalidArgument |
| read a draft | `urn:iki:desk:draft:host:{h}:…` Source | `urn:cap:desk:draft:read:host:{h}` (person only by default, section 11) | none | NotFound |
| read unread state | `urn:iki:desk:unread:host:{h}:…` Source | `urn:cap:desk:unread:read:host:{h}` | none | NotFound |
| read a cursor | `urn:iki:desk:cursor:host:{h}` Source | `urn:cap:desk:cursor:read:host:{h}` (Desk's own feed task; never an agent's) | none | NotFound |
| read a question | `urn:iki:desk:question:id:{q}` Source | `urn:cap:desk:question:read:id:{q}`, held by the agent that asked and by the person | none | NotFound; a sensitive answer reads as "answered" only |
| read an identity | `urn:iki:desk:identity:host:{h}` Source | `urn:cap:desk:identity:read:host:{h}` (certificate and fingerprint; the key is never readable) | none | NotFound |
| read a host's grant | `urn:iki:desk:grant:host:{h}` Source | `urn:cap:desk:grant:read:host:{h}` | `urn:layers:me` as the host allows | Denied, Unavailable |
| grant an agent | `urn:iki:desk:agent` Sink | `urn:cap:desk:agent:write` (person only, trusted path) | none | InvalidArgument (a scope the person lacks) |

The person's capability holds every `urn:cap:desk:*` scope for the hosts they added. An agent's
is an attenuation of it (section 11). `urn:cap:desk:identity:*`, `urn:cap:desk:host:write`,
`urn:cap:desk:join`, `urn:cap:desk:enroll`, `urn:cap:desk:agent:write`, the preference write and the answer
form are never in an agent's capability. Desk's kernel refuses before a request reaches a host.
So an agent can never spend a host grant its person did not hand it, even where the host would
allow it. The host's grant is the certificate's, not the agent's.

### 2.5 Failure modes and refusals

Every refusal is one of Denied, Conflict, InvalidArgument or NotFound, in words, beside the
control that caused it (section 6.2). A transport failure is Unavailable and is shown in the
host's frame, never as a refusal.

| Situation | Kind | Who refuses | What the person sees |
|---|---|---|---|
| A layer the grant does not name | Denied | host (and Desk first, from the cached grant) | the layer is absent from every list; a link to it says "You do not have access to this layer on {host label}." |
| An entry id that is not there | NotFound | host | "This entry is not on {host label}." |
| A `say` the shapes refuse | InvalidArgument (`content`) | host (README:186-194) | the form's note; field notes from Desk's own pre-check (section 6.2) |
| A `say` on a feed by a non-publisher | Denied | host (README:896-897) | the write form is absent; this refusal is shown only if the grant changed while the form was open |
| The same idempotency key with different content (or another `as=`) | InvalidArgument (`idempotency-key`), not Conflict | host (README 0.14.1:792-806, "A say sent again under a token") | "This draft was already sent with different text. Start a new entry." |
| A take another person won | Conflict, naming the winner | host (README:774) | "{winner} took this first." |
| A take addressed to someone else | Denied | host (README:132, 1210) | the Take button is absent; the refusal only if the address changed |
| A `lease=` past `lease_max`, or none where required | InvalidArgument (`lease`) | host (README:810-819) | beside the lease choice |
| A settle after the lease lapsed | Conflict | host (README:838-842) | "Your lease ended at {time}; the offer went back to the space." |
| A feed cursor from another epoch | Conflict | host (README:738-741) | nothing: Desk resynchronizes from 0 quietly (section 7) |
| A join naming a layer that is not public | Denied, same words for private and absent | host (README:524-526) | the host's sentence, unchanged |
| A join or lobby past its rate | Unavailable, naming the bound | host (README:380-381, 503-507) | "{host label} is busy; try again after {time}." |
| A certificate on the deny list, lapsed or revoked | refused at the handshake or per request | host door (README:551-555) | section 8.3 |
| An unknown arrangement | NotFound | Desk (`ui-config.md:152`) | falls back to the default and says so in the status region (`ui-config.md:96-97`) |
| An unsigned or untrusted arrangement | Denied | Desk (`ui-config.md:99-108`) | "This arrangement is not signed by anyone this application trusts." |
| A malformed arrangement | InvalidArgument | Desk at validation | the line and the reason |
| A second identity for a host that has one | Conflict | Desk | "This host already has an identity in this application." |
| An agent asking for a scope its capability lacks | Denied | Desk's kernel | the agent's tool list never offered it; the call is refused in words |
| A descriptor whose `server_cert.sha256` does not match the server | Denied | Desk at the handshake | "The server at {address} is not the one {host label} named. Nothing was sent." |

## 3. The arrangements it ships

Placement is by meaning, not by position: `navigation`, `primary`, `secondary`, `inbox`,
`question`, `status` (section 5). A face decides where each goes.

**`default`.** For a person on a large window.

| Screen | Slots, by meaning |
|---|---|
| `home` | `navigation` (hosts, then layers by kind); `inbox` as `primary`; `question`; `status` |
| `layer` | `navigation`; the layer's entries or tuples as `primary`; the selected entry or offer as `secondary` |
| `entry` | `primary`: the entry; `secondary`: replies (entries `ik:inReplyTo` it) |
| `write` | `primary`: the generated form; `secondary`: the draft list |
| `takes` | `primary`: my takes, held leases first |
| `host` | `primary`: the host's record, fingerprint, grant, "Rotate identity", "Remove" |

**`compact`.** For a small window or a large text size. The same screens. `navigation`
collapses into a `nav` at the top. `secondary` is not shown beside `primary`; it becomes its own
screen reached by a link. Lists show titles only.

**`simplified`.** One task per screen. `home` lists the hosts and three actions ("Read",
"Write", "Work"), as links. Each task is a flow of one screen at a time: choose a host, choose a
layer, then read or write. There is no `inbox`, no `secondary`, and no side-by-side layout. The
`question` slot is a full screen when a question is waiting.

**What differs:** which slots appear together on one screen, how navigation is shown, how
many items a list shows, and the default density and verbosity settings.

**What never differs:** the set of actions a person may reach (every arrangement reaches every
action its capability allows); the trusted-path screens; how a source is named in a frame; what
is refused; what is stored; and the loopback HTML face's availability.

## 4. Flows

A flow is ordered steps, each with a gate. The current step is computed (`ui-config.md:115-117`).
Desk's trusted path is the set named in section 2.3: the keystore's unlock, consent to a join, the fingerprint screen, the invite id and pairing code form, the passphrase field, the changed-server-certificate question, the reader-identity import, and the answer form for an agent's question. Steps 4.1.2, 4.1.5, 4.2.2 and 4.3.3 below
are trusted-path steps. A flow says where they fall, and draws none of them.

### 4.1 First run, with no identity

| Step | Gate (met when) | Absent before the gate is met |
|---|---|---|
| 1. Welcome | none | every host screen; the window shows only this flow |
| 2. Unlock the keystore (trusted path) | ikigai-secret's presence gate `urn:secret:unlock` is passed (Touch ID on macOS), or, for the age-file store, its identity is unlocked with the person's passphrase. This is a gate, not a read of any item | identity creation |
| 3. Add a host: the person gives an address or a descriptor URL, **or**, for a host with no descriptor, its door URL, its `server.crt` file and the operator's SHA-256 pin (section 4.5) | Desk fetched `/.well-known/ikigai/layers.json` over HTTPS and it parses within its bounds (`lib.rs:64-93`, plus `door` and `server_cert`, section 5.1), or the given `server.crt`'s DER SHA-256 equals the pin | the host's name in any list; no request to the door yet |
| 4. Make this host's identity | `urn:iki:desk:identity:host:{h}` exists | any door connection |
| 5. Show the fingerprint (trusted path) | the person pressed "I have it" | the next step |
| 6. Choose: join public feeds (4.3), or enroll with an invite (4.2) | one of the two flows completed | every layer screen for this host |

Step 5 shows the certificate's SHA-256 fingerprint in groups of four hex characters, as text
that can be copied and read aloud. The screen says, in words:

- **What you may send to a host's operator:** this fingerprint, and the certificate itself (it
  is public). The operator uses it to recognize your request in their lobby.
- **What you never send:** the private key, your keystore password, an invite's pairing code
  (it goes into this application only, section 4.2), and any file from this application's
  folders. No operator needs them. Anyone who asks for them is not following this process.

### 4.2 Enrollment by invite

An operator invites a node through the enrollment lobby and grants layer (README:371-414). The
operator's controller (gonk's `onboard`, README:448-485) gives the person an **invite id**
(`urn:iki:onboard:invite:{id}`, `enroll.shapes.ttl:15-16`) and a **pairing code** through a
channel of their own.

| Step | Gate | Absent before it |
|---|---|---|
| 1. Steps 1-5 of 4.1 | identity exists | — |
| 2. Enter the invite id and the pairing code (a form on Desk's trusted path; the code field is masked, `autocomplete=off`, and allows paste, section 10) | both match their patterns | any lobby request |
| 3. Send the enrollment request | the lobby accepted an `onb:EnrollmentRequest` with `onb:invite`, `onb:certificate`, `onb:fingerprint`, `onb:proof` (`enroll.shapes.ttl:14-22`) | the code is cleared from memory now, whether or not the send succeeded |
| 4. Wait for the operator | the grants layer holds a **current** entitlement for this fingerprint that grants at least one layer capability (the approval rule below) | every layer screen; the window says "Waiting for {host label}'s operator to let you in" and offers "Check now" |
| 5. Done | the next connection's grant names at least one layer | — |

**The proof is written down and built.** gonk's controller checks `onb:proof` as lowercase hex
`HMAC-SHA256(key = the pairing code's UTF-8 bytes, message = the fingerprint's ASCII)`, compared
in constant time (gonk `onboard.rs:39-43` in the module doc; `pub fn proof`, `onboard.rs:880-899`,
whose doctest is RFC 4231 test case 2; `proof_holds`, `onboard.rs:901-911`). ikigai-layers-client
posts the same proof (client README:36-41). Desk computes exactly this. So the proof is **bound
to the fingerprint**: a captured proof is useless for any other certificate, and the code never
leaves the machine. gonk keeps the code itself in its keystore and deletes it when the invite is
used (`onboard.rs:39-43`), so the code is single use.

**The approval rule**, as the client applies it (client README:56-59): read **every page** of the
grants layer's `onb:Entitlement` entries (client `onboard.py:145`), honor `ik:supersedes` (the
newest verified entitlement for the fingerprint, which supersedes the one before it, is current),
ignore an expired one (`onb:expires` passed), and treat a current revocation (an entitlement with
no `onb:layerGrant`) or one that grants only gonk access as **refused**, never as approved. Desk
applies the same rule and shows a refusal as "{host label}'s operator did not let this
certificate in." The door still enforces every capability; the rule only decides what Desk shows.

**How Desk learns the grants layer's name.** The descriptor does not publish it (it carries
`door`, `server_cert`, `join` and `public_layers`, client README:153-162). gonk's controller
defaults to `grants` and the lobby to `enroll`, and an operator may rename either
(`onboard.rs:12-13`, the `lobby=` and `grants=` words). The client hard-codes `grants`
(`onboard.py:145`). Desk uses `enroll` and `grants` by default and offers both as optional
fields in step 2, labeled "Only if your operator gave you other names". Every entitlement gonk
grants carries `read` on the grants layer, so an approved node can always read its own
(`onboard.rs:64-65`).

**Waiting.** Before approval the certificate can `say` on the lobby and read nothing
(README:377-379), so it cannot follow a feed that would wake it, and a read of the grants layer
is refused (the client treats that as "pending", `onboard.py:148`). The client polls, backing off
from 5 s to 300 s for up to a day (client README:49-52; `onboard.py:228`). Whether Desk polls the
same way, or checks only at start, at reconnect and on "Check now", is decision 9. The
recommendation is to poll as the client does while the window is open, because the person is
otherwise left to guess when to press a button. The layer host's door reads its trust list at
every handshake, so an approved certificate is accepted on the next connection, unless the
operator set `onboard.trust_reload = "start"`, in which case the door must be restarted first
and the host's `urn:layer:onboard:status` says so (README:411-414). (gonk's own note that it reads
trusted certificates at start, `onboard.rs:56-58`, is about gonk's clients, the `onb:gonkGrant`
half of an entitlement, not the layer host's door.) So Desk says "Approved; {host label} may need
its operator to restart it before you can connect" only when the first connection after approval
is refused, and keeps the approval.

### 4.3 Joining a public feed through open join

| Step | Gate | Absent before it |
|---|---|---|
| 1. Steps 1-5 of 4.1 | identity exists | — |
| 2. Choose feeds: the descriptor's `public_layers`, each a checkbox labeled with its `label` and "on {host label}" | at least one chosen | the join request |
| 3. Consent (trusted path): "Joining tells {host label} this certificate's fingerprint. The host keeps no address (README:562-564). Your access ends after {join_idle_days} days without reading." | the person agreed | the request |
| 4. Send the `onb:JoinRequest` (`lib.rs:323-351`) | the answer's `granted` names `read` on each chosen layer (README:530-535) | the feeds' screens |
| 5. Reconnect | the next connection's grant reads the feeds (README:537-541) | — |

A refusal at step 4 is the host's sentence, unchanged. It names a layer in the same words
whether it is private or absent (README:524-526).

### 4.4 Adding a second host

The same as 4.1 from step 3, then 4.2 or 4.3. A new host always gets a **new identity**
(decision 7). The flow never offers to reuse the first host's certificate, and nothing from the
first host is visible inside the second host's flow.

### 4.5 What Desk keeps of ikigai-layers-client

ikigai-layers-client is the participant tool people use today. Desk keeps these of its rules,
so a person moving between the two meets the same behavior:

- **A host with no descriptor.** The client enrolls with `--door`, `--server-cert` and `--pin`
  (client README:33-37). Desk's add-a-host step accepts the same three: the door URL, the
  `server.crt` file the operator sent, and the operator's SHA-256 pin. Colons and uppercase hex
  are accepted. The pin is checked over the certificate's DER bytes, the client's convention
  (client README:95-98), before any identity is made or any connection opened.
- **Files, briefs and issues.** A layer's shapes may admit `File`, `Brief` and `Issue` entries
  beside messages (client README:335-339). Desk shows a brief's title and repository, then its
  body; an issue's severity and title, then its body; and a **file's name, size, media type and
  digest, never its content** (client README:366-368). Saving a file is the person's act only
  (an agent cannot save, section 11): Desk checks its size and SHA-256 against the entry and
  writes nothing when either differs (client README:384-387); it refuses the same names the
  client refuses (agent and shell configuration names, a leading dot, `:` and the characters
  Windows forbids, a trailing dot or space, Windows device names, invisible characters; client
  README:393-407), never replaces an existing file without asking, and writes to the downloads
  directory by default. **A saved file is never opened or run by Desk**: there is no "Open"
  button, only "Show in folder". A file's text is entry text: memory only, never cached on
  disk (section 9).
- **One certificate per actor.** The client makes one certificate set per actor, so a person and
  their agent are told apart by the door, stamped separately and revocable separately (client
  README:252-257). This bears on decision 12: an agent acting for a person is an actor of its
  own.
- **The pinned server certificate.** The client keeps the door's `server.crt` itself and accepts
  exactly that certificate (client README:258-269). Desk keeps the pinned certificate's PEM in
  the host atom, not only its hash, because ikigai-quic's `connect` takes the server certificate
  as PEM (section 1). **On a changed server certificate** the client keeps its saved
  certificate unless the person forces a change (client README:52-54, 91-93). Desk keeps the
  host id `{h}` and the identity, refuses the connection, and asks the person on the trusted
  path: "{host label}'s server certificate changed. Compare the new fingerprint with the one its
  operator gives you." Accepting replaces only the pin; it is decision 15. Re-adding the host
  instead makes a new `{h}` and a new identity, so it forces a new enrollment or join.

## 5. Several sources in one window

Each host is a source. On a host, each layer is a source too, because a layer is its own read
boundary (README:1135-1136).

**Slots.** Every arrangement places the same named slots. An arrangement may move a slot or
leave it out. It may not add a slot that holds host content:

| Slot | Holds | Source |
|---|---|---|
| `navigation` | hosts, then each host's layers grouped by `kind` (README:139-154) | Desk (labels from hosts) |
| `primary` | the open layer, entry, offer or form | one host |
| `secondary` | an entry beside its list; my takes | one host |
| `inbox` | new entries across hosts, newest first | many hosts, each item framed |
| `question` | an agent's questions to the person | Desk's trusted path |
| `status` | the page's one live region (README.md:667-671, D13) | Desk |

**The frame.** Every piece of host content is in a `group` (one of the sealed kinds,
`src/model.rs:134-181`) whose label begins with the source in words: "{layer label}, on
{host label}". `{host label}` is **the person's own name for the host**, set when they added
it. The host's descriptor label is shown after it as "it calls itself {label}", and never alone.
A host cannot choose the words that identify it in the window.

**What stops one host reading or imitating another:**

- **Separate kernels' reach.** A host's door space answers only names keyed by its own `{h}`,
  and every slot is a region confined to them (`src/region.rs:7-14`). Content from host A cannot
  `reference` a host B name: it is `Unresolved` inside the region.
- **Separate certificates.** Host B never sees host A's fingerprint (section 8), so two hosts
  cannot link the person by it.
- **Separate caches.** Cache keys include `{h}`. A feed's shared copy (README:901-907) is
  shared within one host only.
- **No host markup.** Entry text reaches a face only as text kinds. Raw HTML is dropped and only
  `https:` links pass (`lib.rs:408-506`). An entry cannot draw a frame, a button or a
  trusted-path screen, because it can only produce `heading`, `text`, `list` and `link` nodes.
- **No host-chosen labels on the trusted path.** The fingerprint, consent and question screens
  use only Desk's own words and the person's host label.
- **Links leave the window, and show where they go first.** A link in an entry opens the system
  browser, never the window, and never another host's screen. `/page/...` links are Desk's own.
  Today the reader labels a link with the entry's own text (`lib.rs:442-492`), so "your bank"
  can point anywhere. Desk's link node always carries the **full destination** in words after
  the label ("your bank, https://example.org/login"), and activating it first shows the whole
  URL with its host name set apart and asks "Open in your browser?". Only `https:` passes, as
  today.
- **Images are never fetched.** An image in an entry's Markdown becomes its alt text and its
  destination as a link under the rule above. Desk fetches nothing a host's content names, so a
  host cannot learn when, or whether, the person read an entry.

### 5.1 Content from a host is data, and bounded

Everything a host sends is untrusted input, read under bounds checked **before parsing**, so one
hostile host cannot abort or starve the process that shows the others. Each bound is refused as
that host's error in its own frame, never as a panic:

| What | Bytes | Depth and count |
|---|---|---|
| Descriptor `/.well-known/ikigai/layers.json` | 1 MiB, 30 s (the client's bounds, client README:163-164) | JSON depth 16; at most 256 public layers |
| A definition, context, scheme | 256 KiB each | JSON depth 32; a scheme at most 10,000 concepts; `broader` cycles named, never followed (client README:107-108) |
| Shapes | 256 KiB | at most 64 node shapes and 256 properties; `sh:node` and `sh:and`/`sh:or` nesting depth 8 |
| A page of entries | `limit` × `entry_max` + 2048 per entry (README 0.14.1:122-125), capped at 16 MiB | each entry parsed alone |
| One entry | `entry_max` from the definition, capped at 16 MiB | Turtle or JSON-LD nesting depth 32; at most 10,000 triples |
| Markdown in an entry | the entry's bound | block nesting depth 16; at most 2,000 model nodes per entry, past which the rest is one text node "This entry is longer than Desk shows; save or read it elsewhere." |
| A feed wait answer | 1 MiB | at most 1,000 events |
| A whole screen | — | the model's node bound, as `src/view.rs:79-81` bounds a generated view (`MAX_DEPTH` 3, `MAX_NODES` 256) |

Parsing runs per host on that host's task, and a parser panic is caught at the host's boundary
and shown as "{host label} sent something Desk could not read." The other hosts keep running.

## 6. Reading and writing

### 6.1 An entry's form, generated from the layer

No layer kind is hard-coded. For a layer the caller may `say` on, Desk reads three of the
host's names and composes a `form`:

1. `urn:layer:{layer}:shapes`: the closed node shapes (README:240-246). Each `sh:property`
   becomes an `Input` (`src/form.rs:85`). `sh:path` gives the name. `sh:name` or the context
   term gives the label. `sh:minCount 1` means required. `sh:datatype` maps to the input type
   as `src/form.rs:14-26` maps a contract's types. `sh:in` gives a `choice`. `sh:maxLength`
   bounds the field.
2. `urn:layer:{layer}:scheme`, for a feed: `dcterms:subject` becomes a `choice` of its
   concepts (README:908-910).
3. `urn:layer:{layer}`: `entry_max`, so the form says the size limit (README:233-238).

The three host stamps (`prov:wasAttributedTo`, `dcterms:created`, `ik:seq`) are never fields.
The host refuses them if they are sent (README:20-23). A shape that targets several classes
gives a choice of class first.

**The form is not built; the shape reader is.** `src/form.rs` generates a form from a contract or
an OpenAPI document (`src/form.rs:244`, `src/form.rs:426`), and a layer's `say` contract has one
input, `content`, the whole Turtle document (README:680), so a form from the contract would be
one text area. But a SHACL reader **does** exist: `src/view.rs` reads a shape in any RDF syntax
the host reads, flattened and compacted, taking `sh:targetClass`, `sh:property`, `sh:path`,
`sh:name` and `sh:order` (`src/view.rs:19-26`, its context at `src/view.rs:70-76`), and
generates views from it. `form::from_shape` is built **on that reader**, extending its context
with `sh:datatype`, `sh:minCount`, `sh:maxLength` and `sh:in` (section 16, increment 1).

### 6.1a How an entry of any shape is displayed

The reader hard-codes an entry as a title and a body. Desk displays an entry of any shape
through the same generated view `src/view.rs` builds (`urn:iki:ui:view:generated:{iri}`,
`src/view.rs:5-8`): the entry's classes pick the layer's node shape; each `sh:property` with
a value is a labeled row in `sh:order`, labeled by `sh:name` (else the context term); a value
that is another resource is a link to its own view, within `MAX_DEPTH` and `MAX_NODES`
(`src/view.rs:79-81`); the three host stamps are shown as the frame's "by {author}, {time}",
never as rows; a literal typed as Markdown (`ik:body`) goes through the Markdown reading of
section 5. A known class may have a curated view (`urn:iki:ui:view:type:{class}`) — Desk ships
ones for `File`, `Brief` and `Issue` (section 4.5) — and every other class gets the generated
one. No layer kind is hard-coded.

On submit, Desk's draft resource builds the Turtle about `<urn:layer:new>` (README:680),
escaping literals as `lib.rs:275-289` does, and sends it with the draft's `idempotency-key`
(README:697-714). The renderer runs no code: the face posts field values to the draft
resource, which is a composition in Desk's kernel.

### 6.2 A refusal beside its field

The host refuses a bad write as InvalidArgument naming the argument `content` (README:186), not
the property, so its answer cannot be placed beside one field. Desk therefore:

1. **Validates before sending**, against the same shapes, with ikigai-shacl's subset validator,
   the one the host uses (README:1278-1286). Each violation's `sh:resultPath` gives the field.
   The field's `error` property (`src/model.rs:138-149`) holds the message, and the control
   points at it with `aria-describedby` (README.md:667-671, D13).
2. **Shows the host's refusal at the form**, in the host's words, when the host still refuses.
   A form-level note on the HTML face; the native face's form feedback (`gpui/src/worker.rs:207`).

A refusal from the host always wins over Desk's pre-check. The pre-check only places notes, and
never stops a send the host would accept: if the two disagree, Desk sends and shows the host's
answer.

### 6.3 Tuplespaces: offers, takes, leases and receipts

- **An offer** shows its title, the dropper (as the host stamped it, `prov:wasAttributedTo`),
  when, and whom it is addressed to. "Take" is present only if the caller holds `take` and the
  offer is not addressed to someone else (README:132).
- **A take with a lease.** The definition does **not** publish `lease_max`: its JSON face holds
  `layer`, `label`, `model`, `kind`, `entry_max`, `types`, `feed` and `public` (README
  0.14.1:1051). The lease is the `lease` input of the tuples Delete contract (README 0.14.1:56,
  909-914), so Desk reads it from the endpoint's own contract (`Meta` of `urn:layer:{layer}:tuples`)
  and offers a `choice` of durations. When the contract does not say the bound, Desk offers short
  durations and shows the host's InvalidArgument (`lease`) beside the choice if one is too long.
  Whether a lease is required is learned the same way, or from that refusal.
- **A held lease** shows its end as a time in words ("until 14:30, 25 minutes from now"),
  computed from `layers:leaseUntil` when the screen is composed. It is never a ticking counter
  that a screen reader would hear. "Renew" and "Done" are buttons. "Done" asks for a result IRI
  when the layer's `[result]` requires one (README:181-184).
- **Before a lease ends**, Desk says once in the status region, five minutes before its end,
  "Your lease on {offer} ends at {time}", with "Renew" beside it (SC 2.2.1), never a counter.
  A lease of five minutes or less is said at once, when the take succeeds, in the same words
  and with the same "Renew". The lease choice itself says each duration's end as a time before
  the person takes, so a short lease is never a surprise.
- **A receipt** shows the attempt number, the state (`held`, `done`, `lapsed`, README:833-836),
  the result, and the tuple as taken. A lapsed receipt says "Your lease ended at {time}; the
  offer went back to the space."
- **A lost reply** (a take whose answer did not arrive) is recovered by reading `tuples
  state=taken tuple=<offer>` (README:776-778). Desk does this before telling the person the
  take failed.

## 7. Live updates

- **One wait per host.** Desk holds one `Source urn:layers:feed after={cursors} epoch={e}
  wait=60` per host (README:59, 727-745). It is a long poll the host answers on an event, which
  the README calls "nobody polls" (README:33-34). When it answers, the next wait starts at once.
- **What is refetched.** An event names its layer, `kind` and IRI, but not the entry's type
  (README:722-725). On 0.14.1 the kinds are `say`, `out`, `taken` and `sweep` (README
  0.14.1:817-820), and `returned`, which a lapsed lease logs when its tuple goes back to the
  space (README 0.14.1:933-935); a `sweep` names a retention batch and the layer, not an entry.
  Desk cuts the thread of the page
  of entries (or the tuple list) for that layer, and of the unread count. It does not fetch the
  entry itself until a screen shows it. A `taken` or `returned` event cuts that tuple's offer and
  my takes.
- **Epoch.** A Conflict for another epoch means the host was restored or replaced. Desk drops its
  cursor and unread state for that host, resynchronizes from 0, and says once in the status
  region: "{host label} was restored; unread marks were reset."
- **The HTML face.** Desk's loopback HTML face names its push stream on the page family, and
  each live view declares `data-ui-push` (README.md:207-226). The shell script refetches the view
  quietly and keeps focus (README.md:215-217; ACCESSIBILITY.md:214).
- **The native face.** It has no push stream: a `Screen` reads its screen once (`gpui/src/
  native.rs:211`), and a reload clears every focus handle and refocuses the window's root
  (`gpui/src/native.rs:338-353`). Live updates there need the screen to reload in place and
  **restore focus to the control at the same node path**. That is a change to ikigai-ui-gpui,
  outside this item (section 13, item 9). Until it is made, the native face does not reload a
  screen while a control in it has focus. It says "New entries; press F5 to show them" in its
  status line instead.
- **What no event announces.** No feed event says that a layer's definition, shapes or scheme
  changed, or that the caller's grant changed (the kinds are `say`, `out`, `taken` and `sweep`,
  README 0.14.1:817-820, and `returned`, README 0.14.1:933-935). So:
  - *A changed grant* reaches Desk as a Denied on a read, a write or the wait, or as a different
    `urn:layers:me` at the next connection. Desk then drops its cached grant, rereads
    `urn:layers:me`, and recomposes. A layer that left the grant leaves every list; an open
    screen on it keeps its place and frame and its content becomes "You no longer have access to
    this layer on {host label}." said once in the status region. A layer that joined the grant
    appears in navigation at the next reread. Desk rereads `urn:layers:me` at every reconnect
    and at most every 15 minutes while the window is open (decision 17).
  - *A changed definition or shapes* reaches Desk as an InvalidArgument on a write that its own
    pre-check passed (section 6.2), or at a reconnect. Desk then rereads the definition, shapes,
    context and scheme, regenerates the form keeping every field value whose name is still in
    the shape, and says "This layer's form changed; check your entry before sending." It never
    sends again on its own.
- **A layer held with `read` but not `feed`.** The wait may name only layers the grant holds
  `feed` on (`urn:cap:layer:feed:{each}`, README 0.14.1:58-59), so Desk leaves such a layer out
  of the wait. Its screen says "Not live: new entries show when you refresh", has a "Refresh"
  button (and the reload key, section 16, which does not exist yet), and refetches when opened. It is never polled.
- **A channel with no `kind`.** `kind` is optional and the JSON face gives `null` (README
  0.14.1:214-219, 1051). Navigation groups such layers under "Other layers", after the kinds it
  knows, ordered by label. Nothing is inferred from the model or the shapes, as the host
  requires.
- **Focus never moves** on either face because of an update. New entries are announced only when
  the person turns on the setting `announce-new` (off by default, decision 20), because D13 says live views
  say nothing (README.md:667-671).

### 7.1 Reading pages from a 0.13 or a 0.14 host

- **Forward pages.** Desk pages with `after=` and `limit=`. It never takes a page shorter than
  `limit=` as the end of the layer: when an answer carries `layers:continueAfter` (Turtle triple,
  JSON-LD node or Atom comment), Desk reads on with `after=` that value and the same filters. Only
  an answer with fewer entries than `limit=` **and** no `layers:continueAfter` is the end (README
  0.14.1:109-156). A page refused as `over-budget` names one entry larger than the budget: Desk
  reads that entry alone at its IRI and continues with `after=` its sequence number.
- **The newest first.** A layer's screen opens on its newest entries with `last=N` alone (never
  with `after=` or `limit=`, which is InvalidArgument; README 0.14.1:98-102). A 0.13 host ignores
  `last=` and answers from the start (README 0.14.1:164-168), so Desk checks that the entries
  endpoint's `Meta` declares `last=` before relying on it, and otherwise reads
  `entry-metadata` to find the newest `seq` and pages back from there.

## 8. Authentication

### 8.1 The credential

The client certificate is bound to its holder. The door pins it, the handshake proves
possession of its key (ikigai-quic README:22-28), and the host mints a principal from its
fingerprint (README:537-541). Nothing Desk sends authorizes anyone who does not hold the key.

### 8.2 Where the private key lives

- **macOS:** the Keychain, through ikigai-secret's `keychain` store (ikigai-secret 0.6.0
  README:10-12, 140). Desk generates the key in memory, writes it once through ikigai-secret's
  write face, and reads it into memory when it opens a connection (ikigai-quic's `Identity`
  holds `key_pem` as a string, ikigai-quic 0.8.1 `src/lib.rs:83-86`).
- **Linux and Windows:** ikigai-secret has **no platform keystore** there today. Its stores are
  `file` and `age-file`, and Secret Service is listed as a next slice (ikigai-secret README:140,
  598-599). Desk uses the `age-file` store (ikigai-secret README:181-232), whose items are age ciphertext. Its
  age identity must come from somewhere: on Linux, a passphrase the person types at start, or an
  `age-plugin-tpm` identity; on Windows, the same, or DPAPI once ikigai-secret has a store for it
  (decision 10).
- **Never written to disk in the clear:** the private key, any pairing code, entry text, drafts,
  questions and their answers. Written in the clear on purpose: the certificate (public), its
  fingerprint, host records, cursors and unread numbers, preferences.
- Today's reader writes `client.key` in the clear, owner-only (`lib.rs:142-143`). Desk replaces
  that, and imports an existing reader key once into the keystore and then deletes the file, as
  one atomic migration with a sealed backup (`## Upgrade from older versions`).

### 8.3 Revoked, lapsed or expired

| Cause | How Desk learns | What Desk does |
|---|---|---|
| Joined identity idle past `join_idle_days` (README:554-556) | a read is refused, or the handshake fails | marks the host "Access lapsed", hides its layers, and offers the open-join flow again (4.3) with the same identity |
| An entitlement's `onb:expires` passed, or one with no `onb:layerGrant` revoked it (README:393-395) | `urn:layers:me` lists nothing, or reads are Denied | "Your access to {host label} has ended. Ask its operator." Layers hidden; drafts kept, sealed |
| The fingerprint is on `deny.txt` (README:551-553) | the handshake or every request is refused | the same sentence; Desk never retries automatically |
| `public = true` taken off a feed (README:558-560) | that layer leaves the grant | the layer disappears from the list; its unread state is deleted |
| The server certificate changed and no longer matches the pinned certificate | the handshake fails | Denied, nothing sent; the person is asked on the trusted path whether to accept the new certificate, keeping the host id and the identity (section 4.5, decision 15); re-adding the host instead makes a new identity and forces a new enrollment |

Desk does not make a new certificate on its own. Rotating an identity is a person's action from
the host's screen. It is followed by enrollment or join, because a new certificate is a new
principal (README:409-410).

## Tokens

Desk's credential to a host is the client certificate, bound to its holder (section 8.1). Desk
issues or accepts these other values that a holder could present:

- **The loopback launch token, typed launch code and session secret** (the only bearer values
  Desk issues; section 10.1 gives the whole scheme). The launch token, or the typed launch code
  when a sandboxed browser cannot read the launch file, authorizes one browser tab to start one
  session on Desk's loopback HTML face; the session secret then authorizes that tab to act with
  the person's Desk capability, the push stream included. They **cannot be bound to a key the
  browser holds**: a browser has no client certificate for this, and WebAuthn on `127.0.0.1` at
  every press would be a sign-in the person repeats with no gain (decision 16 weighs it).
  Limits: the launch token and the session secret are each 256 random bits; Desk holds each
  only as its SHA-256 in memory and never logs them. The launch token is minted **per press**,
  never put in an argument list or a URL, single use, and void after 60 seconds. It is written
  in exactly one place, the one-time launch file (mode 0600, in a 0700 directory of the config
  home, deleted on first use or at 60 seconds); `/_desk/open` is the one write Desk admits on it
  alone. The typed launch code is 50 bits, shown only in Desk's window, single use, and void
  after five wrong entries in all or when the person closes its dialog; it is accepted only from
  Desk's own origin. The session secret lives only in the tab's `sessionStorage` (scoped to the
  origin, which includes the port), is sent only as a request header to Desk's own origin (by
  script, for views, form submits and the stream alike), is never a cookie or a URL parameter,
  and ends when Desk quits or the person ends it from the window.
- **An invite's pairing code** (accepted, never sent). The code itself never leaves Desk. What
  Desk presents is `onb:proof = HMAC-SHA256(code, fingerprint)` (section 4.2; gonk
  `onboard.rs:880-899`), which **is bound to the certificate's fingerprint**: it authorizes
  enrolling only the certificate whose fingerprint it was computed over, and that certificate is
  then proved by its key at the handshake. A captured proof cannot enroll another certificate.
  Limits: the controller's (the code is deleted when the invite is used, `onboard.rs:39-43`; the
  operator's approval is still required). Desk holds the code in memory for one request, never
  writes it to disk, never logs it, and clears it after the send.
- **Not credentials:** `idempotency-key` is a dedup token that grants nothing (README:697-714).
  The feed epoch is public (README:1276-1277). Invite ids, entry ids and receipt ids grant
  nothing without the certificate.

## 9. Privacy

- **Entry text** lives in memory only, as in the reader (`lib.rs:17-18`). After a join and a
  read, the config home holds exactly `client.crt` and `client.key`, and no entry text.
  `apps/reader/tests/privacy.rs` pins this today, and Desk keeps it with the key moved out.
- **Caches** are the kernel's memory caches. Desk configures no disk cache for any name under
  `urn:iki:desk:entry:`, `:tuple:`, `:offer:` or `:receipt:`. The README asks views to keep
  entry text out of caches and saved data (README:92-94).
- **Drafts** are age-sealed at rest, to a key in the keystore. A draft is deleted when the host
  accepts it. Decision 11 asks whether drafts persist at all.
- **Unread state and cursors** hold numbers only (an epoch and `seq`s). They do not hold titles,
  authors or ids, so a copy of the config home shows which layers the person follows, and
  nothing they read.
- **Logs** name a host by `{h}`, a layer by name, an error kind, and a count. Desk never logs
  entry text, titles, authors' principals, fingerprints of others, pairing codes, question
  text, a launch token, a launch code or a session secret. `eprintln!` of an error passes through the same filter (today
  `main.rs:24-27` prints host errors whole).
- **Preferences** may reveal a disability (text size, contrast, motion, verbosity). They live in
  the config home, are readable and writable only by the person (`ui-config.md:135-136`), are
  never sent to a host, never put in a request to a host, and never logged. A host sees only
  what any client's requests show.
- **The window title and system notifications** never contain entry text. A notification says
  "3 new entries in {layer label}" and only when the person turns notifications on.

## Upgrade from older versions

Desk has no released version yet, so every stored shape below is version 1. The rules exist now
so the first release can be read by every later one, and so a person moving from
`ikigai-reader` loses nothing.

### Persisted state

The config home is `{home}` (its location is decision 18). Every file is written whole to a
temporary name in the same directory, flushed, and renamed over the old one, so a crash leaves
the old file or the new one, never half of either. `{home}` and every directory in it are mode
0700, and every file 0600, on macOS and Linux; on Windows each has an access list that admits
only the person's account (section 12).

| Atom | File (mode) | Format | Version field | Holds |
|---|---|---|---|---|
| host | `{home}/host/{h}.toml` (0600) | TOML | `version = 1` | label, descriptor URL, door, pinned server certificate PEM and SHA-256, lobby and grants names, added at |
| identity | `{home}/identity/{h}.crt` and `{home}/identity/{h}.toml` (0600) | PEM; TOML | `version = 1` in the TOML | the certificate; its fingerprint, key algorithm and ikigai-secret key name. The key is in the keystore, never here |
| cursor | `{home}/cursor/{h}.toml` (0600) | TOML | `version = 1` | epoch; last `seq` per layer (numbers only) |
| unread | `{home}/unread/{h}.toml` (0600) | TOML | `version = 1` | epoch; last opened `seq` per layer (numbers only) |
| agent | `{home}/agent/{a}.toml` (0600) | TOML | `version = 1` | the agent's name, its list of Desk scopes, when the person granted it (section 11); no secret |
| preference | `{home}/preference.toml` (0600) | TOML | `version = 1` | `name = value` pairs (section 2.2, `{p}` is decision 19) |
| draft (only if decision 11 keeps them) | `{home}/draft/{h}/{d}.age` (0600) | age ciphertext of TOML | `version = 1` inside the plaintext | field values, idempotency key |
| migration record | `{home}/migrated.toml` (0600) | TOML | `version = 1` | which migrations finished, and when |
| reader-import backup | `{home}/backup/reader-{time}.age` (0600, in a 0700 directory) | age ciphertext of the reader's `client.crt` and `client.key` | the import's own version, recorded in `migrated.toml` | the reader's identity, sealed, until deleted 30 days after the import |
| control socket, launch files | `{home}/run/` (0700; files 0600) | socket; one-time HTML | none: never read across versions, removed at start | a launch file lives at most 60 seconds (section 10.1) |
| instance lock | `{home}/run/lock` (0600) | an advisory lock | none | held while Desk runs (section 12.1) |

**The rule for reading older shapes.** Each file is read by its `version`. A reader knows every
version up to its own and reads each older one by an explicit conversion, tested on a fixture of
that version kept in the repository. A file with no `version` is version 1. A file whose version
is **newer** than the reader knows is never rewritten or deleted: Desk shows "This data was
written by a newer Desk" and opens that host read-only. A file that does not parse is moved aside
to `{name}.unreadable-{time}` and said in the status region, never silently replaced. Desk
rewrites a file in its own version only when the person changes it, so a downgrade still reads
everything untouched.

### Importing an `ikigai-reader` identity

The reader keeps `client.crt` and `client.key` (Ed25519, mode 0600) in `$IKIGAI_READER_HOME`, else
`~/.config/ikigai-reader` (`apps/reader/src/lib.rs:107-113`, `lib.rs:127-145`). At first start,
if that directory holds a pair and `migrated.toml` does not record the import, Desk offers it on
the trusted path ("Use the identity ikigai-reader made for {host}?"). It is one migration, done
so that it is **idempotent and atomic**:

1. **Backup.** Seal both files with age into `{home}/backup/reader-{time}.age`, to an age
   recipient whose identity is in the keystore, and fsync. No second clear copy of the key is
   ever made: the reader's own file stays where it is until step 6.
2. **Check the key.** If decision 8 chooses an algorithm ikigai-quic's client does not take for
   Ed25519, stop here: the reader's files stay where they are, the backup is deleted, and Desk
   makes a new identity, which needs a new join.
3. **Write to the keystore** under the name `desk.host.{h}.tls`. A write of the same name with
   the same bytes is a no-op, so a repeat is harmless.
4. **Read back** the key from the keystore and compare it byte for byte, and write the identity
   atom.
5. **Record** the import in `migrated.toml` (atomic rename).
6. **Remove** the reader's `client.key` (the certificate stays; it is public).

**A crash part-way** is resumed from the first step not recorded: steps 1-4 are repeatable and
leave the reader's files untouched; until step 5 is recorded Desk treats the import as not done
and starts again at step 1; after step 5 and before step 6, the next start only removes the key.
If the keystore write or read-back fails, nothing is removed and the person is told. The backup
is deleted 30 days after a recorded import, or by the person from the host screen.

## 10. Accessibility

The native face exposes no accessibility tree (ACCESSIBILITY.md:264-269). So every arrangement
also runs on the HTML face, which Desk serves **on the loopback address only**, as the
accessible way in. The ui-config design asks this of any host with a native window
(`ui-config.md:141-143`).

- **How a person reaches it.** The first window, before any other step, has a button "Open in
  your browser (works with screen readers)". It is the first control in the tab order and the
  first thing on the page. The same button is in the Help menu, and `ikigai-desk --browser`
  does the same from a terminal or the platform's launcher. The installer offers a second
  launcher, "Desk (browser)", that runs `--browser`. A person who cannot see the native window
  reaches the browser this way. Each press mints a new launch token (section 10.1).
- **The same features.** The HTML face composes the same model from the same kernel under the
  same capability. It is a second face, not a second application. The arrangements, flows,
  forms, questions and live views are the same. The trusted-path screens are Desk's own pages in
  the shell. Section 15's tests compare the two faces' models.

### 10.1 The loopback door

- **The door.** Desk serves the HTML face through the crate ikigai-web 0.7.0, the inbound-HTTP
  library the demo host uses (`demo/Cargo.toml:31`; `demo/src/lib.rs:1131`). The library makes
  no request root by default: every `serve*` function takes a `CapFn`, which maps each request to
  the capability it runs under (ikigai-web 0.7.0 (crate) `src/lib.rs:1119-1154`), and
  `public_cap()` is the empty capability (ikigai-web 0.7.0 (crate) `src/lib.rs:144-149`). The
  demo passes its own `cap()`, one fixed capability for every request (`demo/src/lib.rs:1124-1126`).
  Desk's `CapFn` answers the empty capability for a request without a valid `Desk-Session`
  header, and, for one with it, the person's Desk capability plus `urn:cap:kernel:listen` (for
  the push stream below).
- **Admission comes before the kernel.** Three answers never reach the kernel, so an empty
  capability does not refuse them: `OPTIONS`, the `?description` face and the push stream
  (ikigai-web 0.7.0 (crate) README:52-58). So "the shell and nothing else" for a request without
  a session is enforced in Desk's own `AdmitFn` (`EdgeConfig::admit_fn`), which sees every
  request before the door gives any answer. Without a valid `Desk-Session` it admits only a
  `GET` or `HEAD` of the shell document and its static assets, and the one launch write below.
  Everything else is refused `403` there, `OPTIONS`, `?description` and the stream included.
- **Bind and `Host`.** `127.0.0.1` on a port the system chooses, never `0.0.0.0`. `::1` only
  when `127.0.0.1` cannot be bound. The library has no built-in `Host` rule: a host refuses a
  misdirected request with `421` from its own `AdmitFn` (ikigai-web 0.7.0 (crate) README:52-58;
  the doctest at ikigai-web 0.7.0 (crate) `src/lib.rs:270-310` does exactly this for one name).
  Desk writes the whole rule, name and port, in its `AdmitFn`: the `Host` must be exactly
  `127.0.0.1:{port}`, or on the IPv6 listener `[::1]:{port}` with the brackets, where `{port}`
  is Desk's own. Any other name (`localhost` included) or any other port is `421`. This stops
  DNS rebinding, and stops a page on another loopback port from naming Desk. A session made on
  one of the two origins is useless on the other, because its secret is in that origin's
  `sessionStorage`.
- **The push stream.** Live views use the library's server push: with `EdgeConfig::push` set, a
  `GET /_ikigai/push` answers `text/event-stream`, backed by a kernel cut listener under the
  request's capability, and a capability without `urn:cap:kernel:listen` is refused `403`
  (ikigai-web 0.7.0 (crate) README:381-417 and `src/push.rs`). The demo does not set `push`
  (`demo/src/lib.rs:1097`, `door()`). Desk sets it, and its `CapFn` adds the listen scope only
  for a request with a valid session, so the stream is authorized as every other request is.
- **The session, not a cookie.** Cookies are not isolated by port (RFC 6265, section 8.5) and
  `SameSite` treats every port of `127.0.0.1` as one site, so a cookie Desk set would also be
  sent to any other server on a loopback port, including one another local user runs, which
  could replay it to Desk. So Desk sets **no cookie**. Every document Desk serves is **the shell
  only**, with no host content; the shell reads the secret from `sessionStorage` (which another
  port's page cannot read, since an origin includes its port) and sends every view request,
  every form submit and the push stream by script, with the header `Desk-Session`. Today a
  page's document carries its content and a form submits natively; under this scheme neither
  does (section 16). A request without the header gets the shell and nothing else. A write also
  needs an `Origin` equal to Desk's own: Desk's `AdmitFn` calls the library's
  `OriginCheck::check` (ikigai-web 0.7.0 (crate) README:455-462), which refuses an `Origin` of
  `null`, with the one exception below. The scheme is decision 16.
- **The stream carries the header too.** The shell opens the stream with `EventSource` today
  (`assets/shell.js:598-608`; README.md:214-216), and `EventSource` cannot send a request
  header. Under decision 16 option (a) the shell opens it with `fetch`, sending `Desk-Session`,
  and reads the event-stream body itself. The URL carries only `path=` parameters, never the
  secret (the library refuses any other parameter `400`, ikigai-web 0.7.0 (crate)
  README:396-399, and a secret in a URL would be in histories and logs). `fetch` does not
  reconnect or send `Last-Event-ID` on its own, so the shell reopens the stream itself after an
  end or an error, with a backoff, and treats every reopen as a `resync`: it refetches every live
  view once, as it already does when a stream is reopened (README.md:223-225).
- **Launch (one token per press).** "Open in browser", the Help menu item and `--browser` each
  ask the running Desk to mint a fresh launch token. `--browser` reaches a running instance
  through Desk's control socket: a Unix domain socket in a 0700 directory of the config home on
  macOS and Linux, a named pipe whose access list admits only the person's account on Windows.
  With no running instance, `--browser` starts Desk, which then does the same. The token never
  enters an argument list, which other local users can read (`/proc/{pid}/cmdline` on Linux,
  `ps` on macOS). Desk writes it in **exactly one place**: a one-time HTML file, mode 0600 in
  that 0700 directory, deleted on first use or after 60 seconds, whichever comes first. The
  file's form POSTs the token to `/_desk/open` and **submits itself** when the page loads, and
  Desk opens **that file's path** with `open`, `xdg-open` or `start`. `/_desk/open` checks the
  token's hash, refuses it ever after, and answers a no-store bootstrap page that puts a new
  session secret into `sessionStorage` and replaces its own location with `/`, so neither value
  is in the history.
  - **The one write admitted on the token alone.** A page loaded from a file has an opaque
    origin, so its POST arrives with `Origin: null`, which the Origin rule above and test 10
    refuse. Desk's `AdmitFn` therefore admits exactly one write without Desk's `Origin` and
    without a session: a `POST /_desk/open` whose `Origin` is `null` or absent and whose body
    is the token alone. A forged POST from any other page gains nothing without the 256-bit
    token, and the endpoint grants no more than a fresh session.
  - **Timing.** The person does nothing within the 60 seconds: the form submits itself, so the
    limit bounds only the time between the press and the browser loading the file. It is no
    time limit on the person (SC 2.2.1). A slow browser is answered by pressing again.
  - **A used or expired token.** `/_desk/open` answers `403`, `no-store`, with a page that
    starts no session, carries no host content and says: "This link to Desk was already used or
    has expired. Nothing was opened. Go back to Desk and choose Open in your browser again."
  - **A browser that cannot read the config home.** A sandboxed browser may not read Desk's
    file: a Snap browser cannot read hidden folders in the home folder, and a Flatpak browser
    reads only files handed to it through the document portal. On Linux, Desk opens the file
    through the desktop portal's `OpenFile` when one is present, which hands the file itself to
    the browser. When a token is not used within its 60 seconds, Desk's window says "Your
    browser did not open Desk. If it runs in a sandbox, use a code instead" and offers a
    **typed launch code**: Desk opens `http://127.0.0.1:{port}/` (no secret in it), whose shell
    without a session shows one field, "Code shown in Desk's window", and Desk's window shows the
    code. The code is 10 characters from a 32-character alphabet with no look-alike characters
    (50 bits), single use, void after five wrong entries in all or when the person closes the
    dialog, with no time limit (SC 2.2.1) and paste allowed (SC 3.3.8). Its POST comes from
    Desk's own origin, so it passes the Origin rule.
- **What is never kept.** Every response that carries host content is `Cache-Control:
  no-store`, and every entry field, code field and passphrase field is `autocomplete=off`.
  **What a browser may still keep:** its history of Desk's URLs (paths carry a host id, a layer
  name and an entry id, never text or titles); page titles in that history (Desk's titles name
  only the screen and the person's host label); its session-restore and crash-recovery data and
  the memory a hibernated machine writes to disk, which may hold what a tab showed; and a
  spelling dictionary's learned words if the person adds one. Section 9's rule is about the
  files Desk writes; the browser's own stores are the person's browser's, and the browser-face
  help page says so in words.

| Check | Result | Evidence |
|---|---|---|
| HTML face: axe, WCAG 2.2 A and AA, on Desk's screens | Blocked | Not built. Would run `axe/check.mjs` over Desk's pages, as CI's `axe` job does for the demo (ACCESSIBILITY.md:216). |
| HTML face: each kind's role and name in Chromium's tree | Blocked | Not built. `axe/aria.spec.mjs` covers the kinds in the demo (ACCESSIBILITY.md:217); Desk's screens use only those kinds. |
| HTML face: live views refetch quietly and keep focus | Blocked | Not built. The shell's behavior passes for the demo (ACCESSIBILITY.md:214); Desk's views not run. |
| HTML face: field errors beside their fields (D13) | Blocked | Not built; depends on section 6.2. |
| HTML face: reflow at 320 CSS px and 400% zoom | Blocked | Not built, and 400% zoom has no probe in this repo (ACCESSIBILITY.md:238). |
| HTML face: keyboard alone through every flow | Blocked | Not built; no person's pass. |
| HTML face: VoiceOver (macOS, Safari) | Blocked | Not built; the repo's informational VoiceOver job (`.github/workflows/ci.yml`, `voiceover`) could run over it. |
| HTML face: NVDA or JAWS (Windows), Orca (Linux) | Blocked | Not built; nobody has run them. |
| Palette contrast floors, light, dark, high contrast | Pass (inherited) | `tests/palettes.rs` holds every palette table to its floor (ACCESSIBILITY.md:204). Desk adds no color. |
| Native face: VoiceOver, Narrator, Orca | Blocked | GPUI 0.2.2 exposes no tree (ACCESSIBILITY.md:264-269). |
| Native face: keyboard paths and focus on open | Blocked | `apps/reader/tests/window.rs` is macOS-only and CI's macOS input is off (ACCESSIBILITY.md:235). |
| Native face: focus kept across a live update | Fail (by inspection) | A reload clears focus and refocuses the root (`gpui/src/native.rs:345-353`). Section 7 keeps reloads off while a control has focus. |
| Native face: platform high contrast and text size | Blocked | GPUI 0.2.2 reports neither (ACCESSIBILITY.md:270-275). |
| Visible focus and focus order (SC 2.4.7, 2.4.3, 2.4.11), HTML face | Blocked | Not built. The shell's focus ring and DOM order pass for the demo's kinds under `axe/aria.spec.mjs` (ACCESSIBILITY.md:217); Desk's screens and flows not run. |
| Visible focus and focus order, native face | Blocked | Not built; native window tests are macOS-only and input is off in CI (ACCESSIBILITY.md:235). |
| Target size, at least 24 by 24 CSS px (SC 2.5.8) | Blocked | Not built. Would be measured by a Playwright probe over each screen; the native face has no probe. |
| Reduced motion (SC 2.3.3) | Blocked | Not built. Desk adds no animation; the shell's behavior under `prefers-reduced-motion` is not run on Desk's pages. |
| No information by color alone (SC 1.4.1) | Blocked | Not built. By design every state (unread, held, lapsed, refused, source) is in words (sections 5, 6.3); no check has run. |
| Text scale to 200% (SC 1.4.4) | Blocked on the HTML face (not built); **Fail** on the native face by inspection | The native face uses fixed pixel sizes (`gpui/src/native.rs:785`, `gpui/src/native.rs:1408`); section 16, increment 2. |
| Accessible authentication (SC 3.3.8): paste allowed in the pairing code and passphrase fields, no cognitive test | Blocked | Not built. The fields are `autocomplete=off` but never block paste (sections 4.2, 10.1); the native face has no masked input yet (`gpui/README.md:192`). Would be tested by pasting into each field in Playwright. |
| Timing adjustable (SC 2.2.1): a warning before a lease ends, with "Renew"; a lease shorter than five minutes; the launch | Blocked | Not built. Design: a held lease says its end once in the status region at five minutes before `layers:leaseUntil`, with "Renew" beside it; a lease of five minutes or less is said at once when the take succeeds (section 6.3); a session never times out while Desk runs; the launch file's 60 seconds is no limit on the person, because its form submits itself, and the typed launch code has no time limit (section 10.1). Would be tested with an injected clock and a 3-minute lease. |

**What would unblock the native checks:** a GPUI release carrying AccessKit and turned on
(ACCESSIBILITY.md:266-269; `gpui/README.md`, "Accessibility tree"); window tests run in CI on
macOS, Windows and Linux; focus restored by node path after a reload (section 7); and a
person's pass with each platform's screen reader.

## 11. An agent as a user

An agent works through the same model, under a Desk capability its person attenuates from
their own. A person and an agent holding the same grant see the same model.

- **What it sees.** Desk's tool list is its kernel's endpoints the agent's capability allows,
  as a layer host's tool list is its grant (README:35-37). An agent granted
  `urn:cap:desk:read:host:{h}:layer:talk` and `urn:cap:desk:say:host:{h}:layer:talk` sees that
  one layer, reads it and writes to it. Every other layer, host, draft and preference is absent
  from its model, not refused at the face.
- **Its door** is decision 21, and **no agent door is in the first build**: no increment of
  section 16 builds one, and test 4 belongs to the build that adds it. The recommended door
  serves the tool list over standard input and output to an agent process **Desk itself
  starts** for the person (the MCP stdio transport), never over a listening socket. Its proof is
  the pipe: only the process Desk spawned holds it, so the credential is bound to its holder and
  nothing is a bearer token. The agent's grant is stored in its own atom,
  `urn:iki:desk:agent:id:{a}` (section 2.2), as a list of Desk scopes the person chose on the
  trusted path, and is checked by Desk's kernel on each call. Until then, and always for an
  agent that should run without Desk, an agent is an actor of its own with its own certificate
  (section 4.5; decision 12).
- **Drafts.** An agent does **not** read the person's drafts unless the person grants
  `urn:cap:desk:draft:read:host:{h}` to it; it reads its own drafts, the ones it made.
- **What it can never do:** make or use an identity, add or remove a host, join, enroll,
  change a preference, answer a question, or read a launch token or session secret (section 2.4).
- **Attribution.** A write an agent makes goes out under the person's certificate, so the host
  stamps the person's principal (README:20-23). The host cannot tell the agent from the person.
  Desk records in the draft that an agent sent it and shows "sent by {agent} for you" in its own
  window. Whether the agent should have its own certificate, so the host stamps it as a
  `prov:SoftwareAgent` acting for the person (README:258-259), is decision 12.
- **Asking the person.** The agent Sinks a question to `urn:iki:desk:question` (text and a
  choice of answers, or a free answer). The question appears in the `question` slot of the
  window, framed as "{agent} asks", in Desk's trusted path. The person answers there. The
  agent reads the answer at `urn:iki:desk:question:id:{q}`. Where the answer is sensitive (it
  is marked so, or it is a pairing code, a key or a password), the agent reads only that it
  was answered. The answer goes straight to the resource that needs it, and is never typed back
  through the agent.

## 12. Platforms and delivery

**Today.** `cargo run -p ikigai-reader --features wayland,x11 -- <host config> <host state>
<age key> <layers.json>` against a local host only (`apps/reader/src/main.rs:16-23`; `apps/reader/Cargo.toml:13-17`). The
window builds on macOS, Linux, FreeBSD and Windows (`apps/reader/Cargo.toml:35-46`).

| | macOS | Windows | Linux |
|---|---|---|---|
| Window | GPUI, Metal | GPUI, `windows-manifest` (`apps/reader/Cargo.toml:45-46`) | GPUI, `wayland` and `x11` features (`apps/reader/Cargo.toml:13-17`) |
| Key store | Keychain via ikigai-secret | age-file today; no Credential Manager store (decision 10) | age-file today; no Secret Service store |
| Presence | Touch ID (ikigai-secret README:30-33) | none in ikigai-secret | none |
| Config home (decision 18's recommendation) | `~/Library/Application Support/ikigai-desk` | `%APPDATA%\ikigai-desk` | `$XDG_CONFIG_HOME/ikigai-desk` |
| Owner-only files | mode 0600 | ACLs; today's `owner_only` does nothing (`lib.rs:122-125`) | mode 0600 |
| Window tests | GPUI test platform (`tests/window.rs:5`) | none | none in CI |
| Opening the browser | `open` | `start` | `xdg-open` |

**A signed, installable build** would need: a macOS app bundle signed with a Developer ID and
notarized, and a Keychain access group in its entitlements; a Windows MSI or MSIX signed with a
code-signing certificate; a Linux AppImage or Flatpak, with the Flatpak's portal for opening
the browser; a reproducible release build in CI for each target; and a published checksum and
signature per artifact. The updater is not designed here (decision 13).

### 12.1 Two machines, one Desk per config home, and a host that cannot be reached

- **One person on two machines.** Each machine's Desk makes its own identity per host, and the
  private key never leaves the keystore it was made in, so nothing is copied or synced between
  machines. Each machine is therefore its own certificate and, to the host, its own principal
  (README:313-317, 537-541), enrolled or joined on its own: an invite's code is used once
  (section 4.2), so the second machine needs its own invite or join. This is
  ikigai-layers-client's one-certificate-per-actor rule applied to machines (client
  README:252-257). Unread state, cursors and drafts are per machine and never synced. "My takes"
  is this machine's: the host stamps a taker by its certificate, so a lease taken on the other
  machine shows as taken by another principal, and only that machine can renew or settle it. The
  host screen says "This computer's identity for {host label}. Another computer you use has its
  own."
- **One running Desk per config home.** At start Desk takes an exclusive advisory lock on
  `{home}/run/lock`. When another Desk holds it, the new process opens nothing in the config
  home: it hands its request (show the window, or `--browser`) to the running one over the
  control socket (section 10.1) and exits. Two processes writing the same atoms would race on
  cursors, unread state and the reader import. The operating system releases the lock of a
  process that crashed.
- **A host that cannot be reached.** It is Unavailable in that host's frame (section 2.5), never
  a refusal, and the other hosts keep running. Desk retries with a backoff from 5 seconds to 5
  minutes, says "Cannot reach {host label} since {time}; trying again at {time}" in the frame
  once, and offers "Try now". Nothing a host sent is cached on disk (section 14), so after a
  restart with the host unreachable the window shows the host's label and that sentence and no
  layers or entries. While Desk keeps running, what it already holds in memory stays shown,
  marked "Not up to date". On reconnect the feed wait resumes from the stored cursor, so no event
  is lost unless the epoch changed (section 7).
  - **An unsent entry waits.** A send that fails as Unavailable, or whose answer never arrives,
    leaves the draft in place (in memory in the first build, decision 11), marked "Not sent yet:
    {host label} cannot be reached", with "Send now". Desk resends it on reconnect only with the
    **same `idempotency-key`**, and only while the first attempt is within the layer's
    `ik:resendWindow` (README 0.14.1:799-812), so the host stores it at most once and answers a
    repeat with the first answer. Past the window, or on a host that publishes no
    `ik:resendWindow`, Desk does not resend on its own: it says "This entry may have reached
    {host label}. Check the layer before sending it again", and a new send uses a new key.
  - **A take** whose answer never arrived is not retried blind: section 6.3's lost-reply rule
    reads `state=taken` first.

## 13. What this application teaches the principles

Every place the decided principles were unclear, missing or awkward here:

1. **A slot's frame needs a kind, or a rule.** "A frame that names the source" has no kind. The
   sealed kinds (`src/model.rs:134-181`) have `group` with a label. This document makes a frame
   a `group` whose label begins with the source. A face cannot tell a frame from any other
   group, so it cannot draw it in a way an entry cannot imitate. Either a `frame` kind, or a
   rule that only the trusted path's space may emit a group carrying `header` (the `Scope`
   property, `src/model.rs:179`) is needed.
2. **The source's name is the person's, not the source's.** The principles say the frame
   "names the source". They do not say whose name. A host can pick a misleading label. Desk uses
   the person's own label (section 5). The principles should say so.
3. **Two capabilities, not one.** "The narrower of the source's capability and the viewer's"
   assumes the source's capability is known to the composer. Here the source's grant is minted
   by a remote door per connection, and Desk only learns it by reading `urn:layers:me` or the
   join answer. The principle should name a source grant that the application reads and may
   cache, and say what happens when it is stale.
4. **A flow gate that cannot be observed without polling.** Enrollment's "operator let me in"
   gate (section 4.2) has no event Desk can wait on, because before the gate the certificate
   reads nothing, so the participant client polls (client README:49-52). Flows assume a gate's condition is a readable resource. The principles should
   allow a gate that is checked on an explicit action, and say so in the flow's data.
5. **Settings with no person.** `urn:iki:ui:preference:person:{p}:…` assumes a host with people.
   A desktop application has one person and no principal for them. Desk must mint one (decision 19), but the
   principle should say what `{p}` is for a single-person application, and that it must never be
   a remote host's principal.
6. **Forms from shapes.** "Composition produces data" and generated forms both work. But the
   only built generator reads a contract (`src/form.rs:244`), and a layer's contract says
   "content: Turtle". The principle that forms come from a resource's own model needs
   `form::from_shape`. A shape, not a contract, is that model here.
7. **A refusal names an argument, not a field.** "A refusal from the host beside its field"
   cannot be met by the host's answer alone (README:186). The principles should say that a
   form generated from a shape is pre-checked against that shape at the resource, and that the
   host's refusal is shown at the form.
8. **The accessible face needs authentication.** "Run the same arrangements on the HTML face"
   makes a local web server, and that needs a credential that is not bound to its holder
   (`## Tokens`). The principles say nothing about how a local face authenticates. A shared
   rule (loopback only, a launch token per press kept out of argument lists, no cookie, `no-store`,
   `Host` and `Origin` checks made in the door's admission before anything answers, since `OPTIONS`,
   `?description` and the push stream never reach the kernel) belongs in ui-config §7. And a
   header-carried session makes the accessible face script-only (decision 16).
9. **Focus on a live update, native face.** "Focus never moves" holds on the HTML face
   (README.md:215-217) and not on the native one, which rebuilds focus on every load
   (`gpui/src/native.rs:345-353`). The principle should state that both faces keep focus, by
   node path, and the native face must be changed to do so.
10. **Who an agent is, to a host.** "A person and an agent holding the same grant see the same
    model" is true inside Desk. To the host, an agent using the person's certificate *is* the
    person (section 11). The principles do not say whether an agent acting through an
    application should carry its own credential.
11. **An arrangement may not hold a secret, but may it ask for one?** Flows place trusted-path
    steps. A pairing code is entered in an application-drawn form. The principles should say
    that any field whose value is a credential is trusted-path only, and that an arrangement
    cannot place such a field.
12. **Several sources in one list.** The `inbox` slot mixes hosts in one list. A slot composes
    "an element from some source"; one element from many sources, each item framed, is not
    covered. Desk frames each item. The principle should allow a slot whose items each carry
    their own source.
13. **The setting stack's "operator".** A desktop application has no operator. The stack's
    second level (`ui-config.md:55-58`) is empty here, or it is an installer's or a managed
    machine's configuration. The principle should name what fills it.

## 14. What is cacheable

| Resource | Cacheable | Until |
|---|---|---|
| A layer's definition, shapes, context, scheme | yes, in memory | a reconnect, a write the host refuses as InvalidArgument after Desk's pre-check passed, or the person's reload (no feed event announces a change, section 7) |
| A page of entries | yes, in memory | the layer's next `say` event |
| One entry | yes, in memory | never changes (README:51); dropped on window close |
| A host's grant | yes, in memory | a reconnect, any Denied from that host, or the periodic reread of `urn:layers:me` (section 7) |
| Pending tuples and receipts | yes, in memory | the host's own rule: the earliest held lease's `until`, or a write's cut (README:864-872); not on a layer with `retain` |
| Arrangements, screens, flows | yes | the binary's build; a supplied one, its file (`ui-config.md:149-150`) |
| Settings and preferences | yes | a write to the preference atom |
| Secrets, launch tokens, session secrets, questions | **never** | — (ikigai-secret README:13-16) |

Nothing is cached on disk except the atoms marked "stored" in section 2.2.

## 15. Tests that would prove it

1. **Privacy: no entry text at rest.** After join, read, a draft and a send, every file under
   the config home is the certificate, plain atoms of numbers, or age ciphertext, and none holds
   an entry's text. (The reader's half is `apps/reader/tests/privacy.rs` today.)
2. **Two hosts are isolated.** Two `LocalDoor`s with different fingerprints. A screen that
   references host B's names from inside host A's slot is `Unresolved`. Neither host sees the
   other's fingerprint. Cache keys differ.
3. **No grant, no element.** Under a grant without `say` on a layer, the composed model has no
   form for it. Under one without `read`, the layer is absent from every list, and an IRI to it
   is Denied.
4. **An agent's model** (in the build that adds the agent door, decision 21; not the first).
   Under an attenuated agent capability, the model holds exactly the
   granted layers, and the identity, host, join and preference endpoints are absent from its tool
   list. A call to them is Denied before any request reaches a door (count the door's requests).
5. **The form from shapes.** For each layer in `tests/host/layers` and the README's examples,
   the generated form's fields equal the shape's properties minus the three stamps. A shape
   violation is placed on its field. A host refusal is shown at the form.
6. **Takes.** Two Desk instances take one offer: one wins, the other sees "{winner} took this
   first". A lease lapses (with an injected clock) and the receipt reads `lapsed`. A settle after
   it is Conflict.
7. **Live update.** A publish wakes the open wait. The feed page's view is cut once. The entry is
   not fetched until shown. On the HTML face, focus stays on the focused control (Playwright).
8. **Epoch.** A cursor from another epoch is answered Conflict, and Desk resets its unread state
   and says so once.
9. **Revocation.** Put the fingerprint on `deny.txt`: the next request is refused, the host's
   layers disappear, and drafts remain sealed.
10. **Loopback face.** The listener refuses a non-loopback bind; a wrong `Host`, `localhost`, and
    a right host with another port (`421`, from Desk's `AdmitFn`); a second use of a launch
    token and a token after 60 seconds (the "already used or expired" page, no session); a view
    request, an `OPTIONS`, a `?description` and a push stream without `Desk-Session` (`403`
    before the kernel); and a write without a matching `Origin`. It admits a `POST /_desk/open`
    carrying `Origin: null` and a valid token, and no other write with `Origin: null`. A push
    stream opened by `fetch` with the header hears a cut on a view it named. A typed launch code
    is void after five wrong entries. No response sets a cookie, no document carries host
    content, every response with host content is `no-store`, and no argument list Desk starts
    holds a token (the test reads the spawned command line).
11. **The two faces agree.** For every screen of every shipped arrangement, the model the HTML
    face renders equals the one the native face draws. The native face loads through
    `Worker::load`, which is the gpui target's only (`gpui/src/worker.rs:64`); the HTML face's model
    is read from the same kernel name, and the test compares the two models, not the faces.
12. **Arrangements.** Each shipped arrangement validates. Each shows the same set of actions as
    the default (section 3). Switching changes one setting (`ui-config.md:151`).

13. **Enrollment.** Against a host with a lobby and a grants layer: the posted `onb:proof`
    equals gonk's `proof(code, fingerprint)` (its RFC 4231 vector too); a pending read is
    "waiting"; a current entitlement approves; a superseded, expired, revoking or gonk-only one
    does not.
14. **Stored versions and the import.** For each atom in the persisted-state table, a fixture
    of every version ever released is kept in the repository and read by the current build into
    the same model. A file of a newer version opens its host read-only and is left byte for byte
    unchanged; an unparsable one is moved aside and said. The reader-identity import is run with
    a crash injected after each of its six steps in turn, and every restart ends with the key in
    the keystore once, the import recorded once, the reader's `client.key` removed, and one
    backup; run twice, it changes nothing the second time. A downgrade then an upgrade (write
    with build N, read with N-1, then with N again) loses and rewrites nothing.
15. **Two instances, one config home.** A second Desk started on the same config home does not
    open it: it hands its request to the running one through the control socket and exits
    (section 12.1).

## 16. What must exist first, and the first build as increments

What Desk needs that does not exist today, with its state on `main` at `823e965`:

| Needed | State today | Evidence |
|---|---|---|
| The ui-config resource and switching between arrangements | **Not built** (designed) | `docs/design/ui-config.md:3` ("decided 2026-12-22; not built") |
| Slots | **Not built** | `docs/design/ui-config.md:25` |
| Flows (steps, gates, computed current step) | **Not built** | `docs/design/ui-config.md:3`, section 6 |
| The setting stack in the full order, and a person's preference atom | **Not on `main`.** Open PR 120 builds a stack and a preference resource, held **in memory only**, named `urn:iki:ui:preference:person:{p}` where `{p}` is an IRI the caller acts as. So `{p} = local` and a separate `urn:cap:desk:preference:write` do not fit it; `{p}` is decision 19 | PR 120's description, points 1 and "one preference resource per person"; `src/setting.rs:1-11` on `main` has only host-built settings |
| Text scale on the native face | **Not built**: sizes are fixed pixels | `gpui/src/native.rs:785` (`px((30 - level * 2) as f32)`), `gpui/src/native.rs:1408` (`px(16.)`) |
| A masked input on the native face (pairing code, passphrase) | **Not built**: no password hint | `gpui/README.md:192` ("Other field input hints use text editing") |
| A reload key on the native face | **Not built** | section 7's "press F5" needs it; no key binding for reload in `gpui/src/native.rs` |
| Native focus restored by node path after a reload | **Not built** | `gpui/src/native.rs:338-353` |
| The push stream on Desk's loopback door | **Exists in the library, not turned on**: ikigai-web 0.7.0 (crate) serves it when `EdgeConfig::push` is set and the capability holds `urn:cap:kernel:listen`; the demo sets neither | ikigai-web 0.7.0 (crate) README:381-417, `src/push.rs`; `demo/src/lib.rs:1097`, `demo/src/lib.rs:1124-1126` |
| The shell opening the stream with `fetch` and a `Desk-Session` header (decision 16 (a)) | **Not built**: the shell opens `EventSource`, which cannot send a header | `assets/shell.js:598-608`; README.md:214-216 |
| Documents that are the shell only, with every view request and every form submit sent by script with the header | **Not built**: today a page's document carries its content, and a form submits natively | section 10.1; README.md:46 (`pages`: the shell over a page's header, title and fragment, in one document) |
| Desk's `AdmitFn`: the `Host` rule (name and port), the session gate before `OPTIONS`, `?description` and the stream, the Origin check, and the one token-only write `/_desk/open` | **Not built**; the library has the hook and no built-in rule | ikigai-web 0.7.0 (crate) README:52-58, 455-462; `src/lib.rs:270-310` |
| `form::from_shape` | **Not built**; its shape reader is (`src/view.rs:19-26`) | section 6.1 |

**The first build, as increments.** Each ends with a check that must pass before the next.

| # | Increment | Where | Check |
|---|---|---|---|
| 1 | `form::from_shape` on `src/view.rs`'s reader, and the generated entry view (6.1a) | ikigai-ui | test 5 (fields equal the shape's properties minus the stamps) |
| 2 | Native face: a masked input with paste allowed, text scale, a reload key | ikigai-ui-gpui | a window test per control (macOS), and the HTML face's equivalent in `axe` |
| 3 | The setting stack and a persisted preference, after PR 120 settles | ikigai-ui | `tests/setting_stack.rs` plus a restart test that the value persists |
| 4 | Slots as regions confined to one source, with a frame | ikigai-ui | test 2 (`Unresolved` across hosts) |
| 5 | The ui-config resource with switching, and flows with a computed step | ikigai-ui | test 12 |
| 6 | The loopback door on ikigai-web 0.7.0: Desk's `CapFn` and `AdmitFn`, `EdgeConfig::push` with the listen scope for a session, the no-cookie session; and the shell's script-only mode (shell-only documents, views, submits and the stream sent with `Desk-Session` by `fetch`) | ikigai-ui (`assets/shell.js`) / Desk | test 10 |
| 7 | Identity per host in the keystore; add a host (descriptor, or door + `server.crt` + pin) | Desk | test 1, and a pin-mismatch test |
| 8 | Open join to public feeds; reading `feed` and `talk` with `last=` and `continueAfter`; unread | Desk | tests 3 and 8, and a cut-page test against a 0.14 host with a small budget |
| 9 | Enrollment by invite with the built proof, and the approval rule | Desk | test 13 |
| 10 | Live updates, one wait per host | Desk | test 7 |
| 11 | Writing to `talk` from the generated form, pre-checked; drafts in memory | Desk | test 5's refusal half |
| 12 | Two hosts, the three arrangements, the loopback face, the two faces agreeing | Desk | tests 2, 11 and 12; section 10's checks |

## 17. DECISIONS FOR BRIAN

1. **Where the application lives.** Recommendation: **grow it from `apps/reader` in this
   repository** for the first build. The reader is already a workspace member
   (`Cargo.toml:4`), and its manifest says "extracting it later is a move, not a rewrite" (`apps/reader/Cargo.toml:10`).
   It also exercises ikigai-ui's changes (slots, `from_shape`, native focus) in the same pull
   requests. Move it to its own repository when it needs its own release cadence or signing
   secrets.
2. **Its name and its binary's name.** Recommendation: **"ikigai Desk", binary
   `ikigai-desk`**, prefix `urn:iki:desk:`. "Reader" undersells writing and work. Alternatives:
   `ikigai-layers-desktop` (long), `ikigai-lounge`.
3. **Which layer kinds first, and whether writing is in the first build.** Recommendation:
   **`feed` and `talk` channels (README:148-154), and writing to `talk` is in.** Writing is what
   makes it more than the reader, and the form-from-shape work (section 6) is the main test of
   "composition produces data". `inquiry` and `join` kinds are not shown as layers.
4. **Whether tuplespace work is in the first build.** Recommendation: **no; second build.**
   Takes, leases and receipts (section 6.3) double the screens and the tests. The first build
   must finish the identity, several hosts and live updates well first.
5. **Whether it can load an arrangement from outside in the first build.** Recommendation:
   **no: ships its own three only** (`switch = "shipped"`, `ui-config.md:91-94`). Supplied
   arrangements need the trust check (ui-config §9 step 7), which is not built.
6. **The first build's scope.** Recommendation: the increments of section 16, in that order,
   each finished with its check before the next starts. Increments 1-6 are in ikigai-ui and
   are prerequisites; Desk's own build is increments 7-12. Tuplespaces, sealed drafts, supplied
   arrangements, the agent door (decision 21) and an agent's own certificate are not in it.
7. **One certificate per host, or one for all.** Recommendation: **one per host.** Principals
   are opaque per host (README:313-317), and one shared fingerprint would let two hosts link the
   person.
8. **Ed25519 or ECDSA P-256.** The reader makes Ed25519 (`lib.rs:135`). ikigai-quic names P-256
   and P-384 only (ikigai-quic 0.8.1 `src/lib.rs:94-100`), and whether its client accepts an
   Ed25519 certificate is unchecked. ikigai-layers-client makes P-256 by default and P-384 on
   request, and nothing else (client README:233-246). Recommendation: **P-256**, the door's default, and the only curve
   Apple's Secure Enclave holds (a platform fact, not one from a file here). Check with a QUIC test before the first build.
9. **Does enrollment poll?** Options: (a) poll the grants layer as ikigai-layers-client does,
   5 s backing off to 300 s, while the window is open (client README:49-52); (b) check only at
   start, at reconnect and on "Check now". Recommendation: **(a)**, stopping after a day as the
   client does and keeping "Check now". The cost is one small read per interval to one host.
10. **Keystores on Linux and Windows.** Recommendation: **age-file with a passphrase for the
    first build**, and ask ikigai-secret for Secret Service and Windows Credential Manager (or
    DPAPI) stores (ikigai-secret README:598-599). Desk should not write its own.
11. **Do drafts persist?** Recommendation: **in memory only for the first build.** A closed
    window loses an unsent draft, and the window asks first. Sealed drafts (section 9) come later.
12. **An agent's own certificate.** Recommendation: **not in the first build**, which has no
    agent door (decision 21). When the door comes, the agent uses Desk's kernel under an
    attenuated capability and the person's certificate, and Desk records "sent by an agent".
    Later, an agent gets its own certificate enrolled as a `prov:SoftwareAgent` acting for the
    person (README:258-259), so the host stamps it. ikigai-layers-client's rule is one
    certificate per actor, so a person and their agent are told apart, stamped apart and revoked
    apart (client README:252-257). The build with the agent door departs from that rule for an
    agent working inside Desk's window, and says so in the window; an agent that works on hosts
    by itself must have its own certificate.
13. **The updater.** Not designed here. Recommendation: **decide after the first signed build**;
    until then, a person downloads a new version. List the options then (platform stores,
    Sparkle and WinSparkle, a signed self-update).
14. **Fix the reader's capability now?** `ikigai_reader::capability()` is root while its comment
    says attenuated (`lib.rs:699-702`). Recommendation: **fix it in the first Desk pull
    request**, as part of section 2.4, not separately.
15. **A changed server certificate.** Options: (a) refuse and make the person re-add the host,
    which makes a new identity and forces a new enrollment; (b) keep the host id and identity and
    ask the person on the trusted path to accept the new certificate after comparing its
    fingerprint with the operator's (section 4.5); (c) accept silently when the descriptor,
    fetched over system-trusted HTTPS, names the new hash. Recommendation: **(b)**, with the
    descriptor's new hash shown beside the new fingerprint as a hint, never as the decision.
16. **The loopback session scheme.** Options: (a) a session secret in the tab's
    `sessionStorage`, sent as a header, with no cookie and documents that carry no host content
    (section 10.1); (b) an `HttpOnly; SameSite=Strict` cookie, which every other loopback port
    also receives (RFC 6265, section 8.5); (c) WebAuthn on the loopback origin at every press.
    Recommendation: **(a)**. It makes the HTML face **script-only**: every document is the
    shell with no content, and every view, every form submit and the push stream are sent by
    script with the header (the stream by `fetch`, since `EventSource` cannot send one). A
    browser with script turned off gets the shell and a sentence saying the browser face needs
    script, where today's pages also work without it (README.md:41, the theme chooser's Apply
    button "for a page with no script"). The live views already need script. The shell's change
    is listed in section 16 and is increment 6.
17. **How often Desk rereads a host's grant.** Options: only on a reconnect and a Denied; or
    also every N minutes. Recommendation: **also every 15 minutes while the window is open**,
    because no feed event announces a changed grant (section 7).
18. **The config home's location.** Options: (a) the platform's application-support directory
    (`~/Library/Application Support/ikigai-desk`, `%APPDATA%\ikigai-desk`,
    `$XDG_CONFIG_HOME/ikigai-desk`), with `$IKIGAI_DESK_HOME` overriding it; (b) the reader's
    convention, `~/.config/ikigai-desk` on every platform (`apps/reader/src/lib.rs:107-113`);
    (c) ikigai-layers-client's, `~/.ikigai/...` (client README:43-45). Recommendation: **(a)**,
    each platform's own place, with the override for tests, and the reader's directory read only
    by the one-time import.
19. **What `{p}` is.** Options: (a) a constant `local`; (b) a stable IRI minted once per
    operating-system account, `urn:iki:desk:person:id:{ulid}`, that the person's Desk capability
    acts as, which fits open PR 120's preference resource; (c) the OS account name, which links
    the person to their machine. Recommendation: **(b)**, never sent to a host. This waits on
    PR 120; nothing in it is assumed decided here.
20. **`announce-new` off by default.** Options: off (live views say nothing, D13,
    README.md:667-671); on for the `inbox` only; on. Recommendation: **off**, with the setting
    offered on the first live view's help and in the `simplified` arrangement's defaults asked
    once, because an unexpected announcement interrupts a screen reader's reading.
21. **The agent door, and whether it is in the first build.** Options: (a) MCP over standard
    input and output to an agent process Desk starts for the person, the pipe being the proof
    (section 11); (b) a local socket in the 0700 run directory that any agent process of the
    person's account may connect to, which needs a credential the agent presents (a bearer value
    for `## Tokens`, or a certificate of its own) because the account alone does not tell agents
    apart; (c) no agent door: an agent works on hosts directly as its own actor with its own
    certificate (ikigai-layers-client, client README:252-257), and Desk shows its entries like
    anyone's. Recommendation: **(c) for the first build**, since no increment of section 16
    builds a door and test 4 has nothing to run against, then **(a)** in a later build, with
    test 4 as its check. (b) is not recommended: it adds a bearer value for no case (a) misses.
