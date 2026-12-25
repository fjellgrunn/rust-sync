# Source map · fjell-sync 0.1.0

Check `fjell-sync` in Cargo.lock. The default crate name in source is `fjell_sync`. Check for a local dependency rename in Cargo.toml.

## Start here

- [`start`](https://github.com/fjellgrunn/rust-sync/blob/f2b2792c1548837ab48ec5243e14771f301ca9f8/src/lib.rs#L75) · declaration
- [`checkout`](https://github.com/fjellgrunn/rust-sync/blob/f2b2792c1548837ab48ec5243e14771f301ca9f8/src/lib.rs#L206) · declaration
- [`edit`](https://github.com/fjellgrunn/rust-sync/blob/f2b2792c1548837ab48ec5243e14771f301ca9f8/src/lib.rs#L214) · declaration
- [`reconcile`](https://github.com/fjellgrunn/rust-sync/blob/f2b2792c1548837ab48ec5243e14771f301ca9f8/src/lib.rs#L235) · declaration

Use the updated authority returned by reconciliation. Test a valid replay, reused ID with changed intent and an unauthorized attempt. Keep persistence outside the deterministic state transition.

Use these anchors to inspect the declarations and the relevant examples in a single revision. A file path is a reference for reading source. It does not grant a supported deep import. Confirm argument and return types before editing the caller.

## Read a check before implementing

- [`offline_steps`](https://github.com/fjellgrunn/rust-sync/blob/f2b2792c1548837ab48ec5243e14771f301ca9f8/tests/offline.rs#L11)
- [`replay_and_rejection`](https://github.com/fjellgrunn/rust-sync/blob/f2b2792c1548837ab48ec5243e14771f301ca9f8/tests/offline.rs#L44)
- [`coupled_fields`](https://github.com/fjellgrunn/rust-sync/blob/f2b2792c1548837ab48ec5243e14771f301ca9f8/tests/offline.rs#L96)
- [`validate_saved_receipts_and_distinct_actors`](https://github.com/fjellgrunn/rust-sync/blob/f2b2792c1548837ab48ec5243e14771f301ca9f8/tests/offline.rs#L124)
- [`full_valid_journal_accepts_duplicate_only`](https://github.com/fjellgrunn/rust-sync/blob/f2b2792c1548837ab48ec5243e14771f301ca9f8/tests/offline.rs#L169)

The [reference file](https://github.com/fjellgrunn/rust-sync/blob/f2b2792c1548837ab48ec5243e14771f301ca9f8/tests/offline.rs) comes from `f2b2792c1548837ab48ec5243e14771f301ca9f8`. Its SHA-256 is `9ee29df834bd246065e4735b0e60904a7209cac22c25cbefce6fda5635caadfd`. Compare the complete file at that commit with the recorded bytes if there is a version discrepancy.

## Catch the wrong result

Revoke the grant before delivery or advance the authoritative revision. A stale or disallowed change must not overwrite the newer value.

[Run the source checks](verify.md) · [Plan an integration](use.md)
