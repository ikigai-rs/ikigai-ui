# Source contracts for as-of lenses (ledger #4574)

## Decision and boundary

An as-of answer needs two independent commitments: the source retains its history, and the
lens query reconstructs the state at the requested instant. Today `Lens::as_of` asserts only
the latter, and the store takes no snapshots. A timestamp filter alone cannot recover deleted
or replaced data. The source commitment belongs to the source's contract, not to a lens or a
caller-supplied context. This proposal needs a core Description and Meta projection change;
therefore this spike stops here. It does not implement a refusal or change core.

## Proposed contract

Add an optional `append_only` property to the Source action in ikigai-core's `Description`,
projected through Meta in ikigai-vocab as a documented boolean term. Absence and `false` both
mean **not established**, not proof of mutation. Only the source endpoint's implementer, or a
host responsible for binding that endpoint and its backing data, may assert `true`. A lens
writer, context author, or reader cannot supply the assertion. The property applies to the
specific graph resource and its Source representation resolved in the active scope, not to a
name prefix merely because one member is append-only. Family implementations may advertise it
for each resolved member only when they can uphold the contract for every such member.

`true` promises that previously exposed historical facts remain available and unchanged for
the lifetime of the contract, including across compaction, correction and retention. Corrections
must be represented as new facts, not silent replacement. The source must also document the
time semantics and completeness needed by its consumers: append-only alone does not prevent
late or backdated facts, and does not prove that a timestamp filter reconstructs a historical
state. A lens may declare `as-of` only when its query accounts for those semantics. The flag is
a contract, not a mechanism that enforces storage behavior.

## Issue-time rule

Before executing an as-of query, resolve the actual complete graph set after focus substitution
and corpus narrowing, under the same effective scope and attenuated capability as the query.
Read each graph's Source contract through Meta in that scope. Require an explicit, well-formed
`true` for every graph as well as the lens's `as-of` variable. Missing, denied, malformed or
unavailable Meta, an empty or indeterminate graph set, and any unasserted graph fail closed.
Say, for example, “Events: not shown as of … because its sources do not all declare retained
history.” Avoid identifying a graph the caller cannot discover. The direct result endpoint must
refuse too, before issuing the query; the view must render the same reason as words. Apply this
rule to diff requests through the same result path. Present-time requests continue as before.

The query execution contract must guarantee that this graph set is exhaustive: a query cannot
read an unverified default dataset, external `SERVICE`, `FROM`, or another graph through a
separate path. If the store cannot establish that guarantee, refuse the as-of request. Do not
assume that a lens's graph list alone restricts all query reads. The source contracts and query
must refer to the same resolved bindings and contract generation; rebinds or contract changes
must invalidate cached results or force revalidation. A check followed by an independently
rebound source would otherwise be a time-of-check/time-of-use hole. The concrete atomicity and
cache API need agreement with core/store before implementation.

## Reproduction and acceptance

On the starting revision, add this test to `tests/context.rs` and run
`cargo test --test context an_as_of_lens_over_an_undeclared_source_refuses -- --nocapture`:

```rust
#[test]
fn an_as_of_lens_over_an_undeclared_source_refuses() {
    let kernel = host();
    let march = ctx(r#"{"label":"March","as-of":"2026-03-01T00:00:00Z"}"#);
    let n = in_context(&kernel, "elsewhere", &viewer(), &march).unwrap();
    let said = words(&n);
    assert!(said.contains("not shown as of"), "source was accepted: {said}");
    assert!(!has_table(&n), "source was rendered: {said}");
}
```

It fails: the `elsewhere` lens declares `as-of`, its graph has no append-only declaration,
and the view says `Elsewhere | In the context “March”: as of 2026-03-01T00:00:00Z. | label | other`.
The failing test is recorded here rather than committed to the passing test suite while the
contract is unavailable.

Once the contract and exhaustive-read guarantee exist, add this as a passing regression test,
plus direct-result and diff refusals; mixed, missing, denied and malformed source declarations;
empty/default and corpus-narrowed datasets; rebinding/cache invalidation; and a positive test
with all source contracts asserted. Verify that a lens with no `as-of` still refuses and that
ordinary present-time reads still work. Tests should also cover how late and corrected facts are
interpreted by an actual history-aware query.

## Upgrade from older versions

The eventual implementation will refuse as-of lenses that previously worked if any source has
not explicitly asserted the new contract. Source owners must establish the retention and time
semantics before declaring it; lens owners must verify their query against those semantics. Until
then, use a present-time context or a source that can provide a real historical answer. This
spike makes no runtime change.
