# Read independent revisions with a Rust peer

The [read-1 profile](https://github.com/fjellgrunn/specification/blob/eaea307349c9fc52f56a4ccca7fab1ab10fc7c38/docs/read-1.md)
uses one **exact** revision per owner. These clocks advance independently.
Use this reader only for disjoint partitions. For overlapping sets or joins,
resolve shared identities and authority in the host before aggregation.

## Run the seven reads

```sh
cargo test --locked --all-targets
cargo run --locked --example read1 < fixtures/build-84.json
```

The [example](../examples/read1.rs) reads a synthetic fixture from stdin,
uses a one-ID page and emits one joined answer body per step. It ignores
`expected`. The [tests](../tests/cut.rs) independently check the output.
The fixture comes from [conformance](https://github.com/fjellgrunn/conformance/blob/36abd6c9ae473c8739154ddcef70152aae141fa6/fixtures/fjell-adaptive-v1/read-1/build-84.json)
with SHA-256 `6ae64316dc3d54fa26b5b46a44c1d92e2a6af42ef8bc69631fcb441207f04fb9`.

| Read | Expected conclusion |
|---|---|
| Stale and missing | Observed 3. Both confirmed fields are null. |
| Count before detail | Confirm 2 of 9. Linux 1 is known. Mac needs detail. |
| Detail complete | Linux 1 and Mac 2. |
| Linux r3 count | Still 2 of 9. Withdraw Linux 1 and any claim based on it. Keep Mac 2. |
| Linux r3 detail and replay | Linux 0 and Mac 2. Old reports have no effect. |
| Linux r2 requested again | Report unavailable history. Ask an authorized history provider or stop. |
| Linux r3 disagreement | Report disputed. Wait for a newer owner decision. |

## Host boundary

```rust
use fjell_sync::read1::{Provider, VIEW};
use serde_json::json;

let scope = json!({
    "audience":"synthetic-1", "policy":"visible/1", "schema":"ci/1",
    "key":{"kt":"build","pk":84}, "filters":{}, "order":["shard","id"]
});
// Synthetic single-owner demonstration. Real hosts recheck a live grant.
let mut peer = Provider::new(&scope, &["linux"], 32, || true)?;
peer.accept("linux", &[json!({"shard":"linux","rev":2,
    "failed":1,"total":3,"ids":[1]})])?;
let page = peer.read(VIEW, &scope, &json!({"linux":2}), "ids", None)?;
assert_eq!(page.answer["ids"], json!([["linux",1]]));
```

1. Authenticate the principal and authorize each record before counting.
   Allocate one provider for that audience, policy, schema, full typed key
   and owner set. Rotate the opaque audience on any visibility change.
   The callback must recheck that precise grant on every operation.
2. Bind the authenticated issuer to its shard independently of the message.
   Reject oversized inputs and duplicate object keys before parsing JSON.
   Keep ingestion private. A batch is atomic for one owner. A bound stream
   can omit both `view` and `build`. A full message includes both.
3. Use `merge` only between trusted replicas of that grant. A higher
   revision replaces the entire lower one. A compatible list refines a
   count. Disagreement on counts, totals or lists propagates as a dispute.
   An authoritative deletion has a new revision and an empty snapshot.
4. Expose only an authorized read. Count mode omits identities. ID mode
   returns only exact, undisputed IDs. A missing list differs from `[]`.
   Keep the binding and answer together. Follow `next.as_ref()` with the
   same arguments and append identities only. Each page repeats counts and
   gaps. After a changed generation, discard partial pages and start over.
   Reauthorize first. A denial must disclose no owner metadata.
5. Discard the instance and continuations on revocation. Restore trusted
   owner snapshots before serving after restart. This module has no durable
   journal, network transport, historical archive or model annotations.

## Compatibility and limits

The exact reader follows the [TypeScript read provider 0.1.0](https://github.com/fjellgrunn/read-provider/tree/555472e3fe95b4f71dab02a5a5dfe075641da317).
Each grant permits 1–64 distinct ASCII owner names, 256 reports per batch,
4096 tests per owner and 1–4096 IDs per page. The largest aggregate is
262144. Owner names match `[A-Za-z0-9][A-Za-z0-9_-]{0,63}`.

Host labels and string IDs have 1–256 Unicode scalar values and exclude NUL.
Keys preserve up to five immediate-parent-first locations. The root and
each parent must have distinct kinds. The pinned Rust schema checks the
kind alphabet `[A-Za-z][A-Za-z0-9_]{0,63}` and rejects reserved names.
Exact reads normalize equivalent safe integer encodings, including `-0`
to numeric `0`. The string `"0"` remains a different ID.

Rust uses an opaque in-process cursor tied to the current generation.
TypeScript issues string tokens and retains up to 128 continuations.
The Rust implementation has no optimizer or server-side cursor cache.
Its host must convert authorization errors to `false` and drop the provider
when a grant ends. The TypeScript provider can also close an instance.
Rust can ingest a full authorized payload or a row inside a bound stream.
For the TypeScript provider, bind view and build in the host and send
only the row. Both readers check the permitted issuer on each batch.

## Migration and rollback

The new module is opt-in. Existing edit state and receipts keep their
0.1.0 format. Pin the reviewed source revision and consumer lockfile.
Start with synthetic data. Abort on a wrong identity, leaked owner,
stale page acceptance, or mismatch against the fixture. Disable this
read path, discard cursors and derived answers, and restore the previous
consumer lockfile. Run `cargo test --locked --test offline` at the old
revision. Preserve authoritative snapshots, edit history and receipts.

The separate [cut example](../examples/cut.rs) is a local comparison
adapter. Each synthetic JSON line supplies full Build 84 messages, a
three-owner minimum revision map and a boolean detail flag. It advances
the requested cut to the highest observed revision where necessary and
holds back partial identity lists. Its minimum-revision behavior and output
shape are specific to those comparison tests. It requires plain unsigned
integer syntax for counts and IDs. Use `read1` for exact reads.
