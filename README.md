# fjell-sync · Rust

Check out a permitted view and submit a patch with its base revision. Reconciliation distinguishes an exact retry from a conflicting edit.

[Source release 0.2.0](https://github.com/fjellgrunn/rust-sync/tree/e396abf186c2644e628a183c79c27419ca9fb3ed) · [Tests](tests) · [Integration checks](docs/playbooks.md)

## Reconcile two edits

Two clients read the same revision. Accept a permitted change from one client and replay it with its original operation ID. The revision should advance once. Check the other client’s older revision before applying its patch.

**Public API** · `start`, `checkout`, `edit`, `reconcile`

## Install in an application

Use Rust 1.89 or later with Git. Add this line under `[dependencies]` in `Cargo.toml`.

```toml
fjell-sync = { git = "https://github.com/fjellgrunn/rust-sync", rev = "e396abf186c2644e628a183c79c27419ca9fb3ed" }
```

This command installs `0.2.0`. The [portable comparison](https://getfjell.com/sync.html?language=rust) also covers the original [`0.1.0` release](https://github.com/fjellgrunn/rust-sync/tree/f2b2792c1548837ab48ec5243e14771f301ca9f8). Its examples use the earlier dependency set.

[API reference](https://getfjell.com/sync.html?language=rust) · [Diagram](https://getfjell.com/diagrams.html?language=rust#flow-sync) · [Dependencies](https://getfjell.com/architecture.html?language=rust#part-sync)

**Source version 0.2.0** · [Specification](https://github.com/fjellgrunn/specification) · [Conformance](https://github.com/fjellgrunn/conformance) · [Playbook](docs/playbooks.md) · [Agent guide](AGENTS.md) · [TypeScript](https://github.com/fjellgrunn/sync) · [Python](https://github.com/fjellgrunn/python-sync)

## Confirm a count at known revisions

The optional [read-1 consumer](docs/read-1.md) joins authorized, disjoint
shard snapshots in memory. A newer count withdraws older identities even
when the number of failures stays the same. Replay all seven cuts with
`cargo run --locked --example read1 < fixtures/build-84.json`.

## Run locally

Rust 1.89+ with Cargo and a system linker. Git is required for pinned source dependencies. Run at the repository root.

```sh
cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings
cargo test --locked && cargo run --locked --example demo
```

```rust
use fjell_sync::{start, checkout, edit, reconcile};
use serde_json::json;
let state = start(&d, scope, &record)?;
let device = checkout(&d, &state, &grant)?;
let request = edit(&device, "device-1", &json!({"shirt":11}))?;
let result = reconcile(&d, &state, &request, &grant, now)?;
```
[Runnable example](examples/demo.rs).

## One authority per scoped record

1. Call `start` once for a complete, validated Item with a stable scope.
   Never recreate that authority to service a retry.
2. The server constructs an authenticated grant binding `scope`, `actor`,
   the complete `key`, a declared `view` and the allowed `writable` subset.
   Send only the result of `checkout` to the device. A view must be safe
   for the actor to read, including its key.
3. Build `edit` with a unique operation ID, original revision and selected
   field changes. Keep the exact envelope durable and private while offline.
   Do not accept a grant, server clock, actor or full replacement from a client.
4. In a server transaction, read the latest private state, reauthorize,
   call `reconcile` and atomically store `next` with its receipts. Acknowledge
   only after commit. A duplicate operation with an identical payload returns
   the original outcome. Reuse with a different payload fails. A replayed
   outcome may be older than the current head. Refresh the view.
5. Invalidate dependent caches after commit using the returned changed view
   names. Check revisions even for views whose selected values did not change.
   Keep the authoritative record and all receipts on the server.

## Conflicts are explicit

Strict mode rejects any stale revision. Set `mode: "disjoint"` in a trusted
grant only when a field may merge independently. The authority tracks the
last change of every field. Even a change from 7 to 11 and back to 7 conflicts
with a disconnected edit based on the first 7. A change with any conflict
leaves the entire record intact. Retry a reviewed resolution with a fresh
checkout and new ID. For linked fields such as currency and an integer
amount, use strict mode or `guards: [["currency","amountMinor"]]`. Guards
detect concurrent changes to any field in the specified group. They do not
enforce application-specific invariants on a new value.

This preview handles scalar patches to one existing, live Item. The server
must process **all** updates through its revision protocol. It does not
allow reparenting, creation, deletion, reference changes or cross-record
transactions. Caller-provided timestamps use the profile's millisecond UTC
format. Bound operations and bytes. Each authority keeps up to 4096 receipts,
including no-ops and conflicts. At capacity new operations fail closed.
Keep the complete ordered journal. The server checks its operation IDs,
scope, edit fields, outcome shape and revision sequence before checkout or
replay. On `STATE` stop and investigate the stored history. Recover from a
verified backup. Do not reset the authority or drop a damaged receipt.
These consistency checks cannot authenticate an untrusted journal.

No automatic eviction, network delivery, background retry or device storage
is assumed. Design retention and migration before deploying a durable service.

[SQLite authority](https://github.com/fjellgrunn/python-sync/blob/main/src/fjell_sync/sqlite.py)
shows the transaction boundary, including a durable reply on reconnect.

The synthetic Cup and Ledger records are adapted from [example-team](https://github.com/fjellgrunn/example-team/tree/785acd728d555d5a5e91841f5bb22b3ba64e72cc/fixtures) under Apache-2.0.
