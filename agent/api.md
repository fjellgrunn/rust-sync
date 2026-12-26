# Source map · fjell-sync 0.2.0

Check `fjell-sync` in Cargo.lock. The default crate name in source is `fjell_sync`. Check for a local dependency rename in Cargo.toml.

## Start here

- [`start`](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/src/lib.rs#L76) · declaration
- [`checkout`](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/src/lib.rs#L207) · declaration
- [`edit`](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/src/lib.rs#L215) · declaration
- [`reconcile`](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/src/lib.rs#L236) · declaration

Use the updated authority returned by reconciliation. Test a valid replay, reused ID with changed intent and an unauthorized attempt. Keep persistence outside the deterministic state transition.

Use these anchors to inspect the declarations and the relevant examples in a single revision. A file path is a reference for reading source. It does not grant a supported deep import. Confirm argument and return types before editing the caller.

## Read a check before implementing

- [`offline_steps`](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/tests/offline.rs#L11)
- [`replay_and_rejection`](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/tests/offline.rs#L44)
- [`coupled_fields`](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/tests/offline.rs#L96)
- [`validate_saved_receipts_and_distinct_actors`](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/tests/offline.rs#L124)
- [`full_valid_journal_accepts_duplicate_only`](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/tests/offline.rs#L169)

The [reference file](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/tests/offline.rs) comes from `a44bfa702567fe746c7b7b89f079ba32b4ea63e7`. Its SHA-256 is `9ee29df834bd246065e4735b0e60904a7209cac22c25cbefce6fda5635caadfd`. Compare the complete file at that commit with the recorded bytes if there is a version discrepancy.

## Catch the wrong result

Revoke the grant before delivery or advance the authoritative revision. A stale or disallowed change must not overwrite the newer value.

[Run the source checks](verify.md) · [Plan an integration](use.md)

## Exact owner cuts

See [read1::Provider](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/src/read1.rs)
for `new`, `accept`, `merge` and `read`. The [consumer checks](https://github.com/fjellgrunn/rust-sync/blob/a44bfa702567fe746c7b7b89f079ba32b4ea63e7/tests/cut.rs)
have SHA-256 `151e8e3bf3fe59380020393c74a29b01232f8d00f402a854e478bfbf151c34ff`. Keep all page bindings and trusted state inside the authorized host.
