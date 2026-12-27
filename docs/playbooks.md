# Fjell Sync playbook · Rust

1. Start two clients from the same record at revision one. Submit one field change twice with the same operation ID. Require one revision increment. A competing edit based on the old revision should conflict.
2. In disjoint mode, change a second field. Keep the first change, reference keys, parent locations and hidden fields intact. Test an intervening change that was later reversed.
3. Revoke write access before replay. The receipt must not grant permission.
   Change the tenant or parent and expect rejection.
4. Simulate a disconnect after server commit. Resend the identical envelope.
   Check no extra write or duplicate notification. Resolve conflicts only by
   refreshing and sending a new deliberate edit.

## Verify in a clean checkout

```sh
cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings
cargo test --locked && cargo run --locked --example demo
```

Record the revision and versions used. Keep real customer records and connection
strings out of reports. When the expected behavior changes, add a small failing
fixture to [Conformance](https://github.com/fjellgrunn/conformance) and name the affected guarantee.

## Resolve an exact owner cut

Use the [read-1 playbook](read-1.md) and its seven synthetic reads. Verify
the Linux identity withdrawal, retained Mac support and rejection of old
cursors before allowing this optional reader in a host.
