# Temporary zbus 5 backport

Based on the MIT-licensed zbus 5.19.0 library from crates.io, archive SHA-256
`5db4be7c075cb421e4b7ee645541604239bd243ba7c357511f4ff3a74b555907`.
The normalized manifest drops standalone examples, integration tests and benchmarks.
The local version identifies this source in Cargo.lock.

For [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html),
the v5 serde decoder consumes unknown header variants, rejects reserved field
zero and masks unknown flag bits. See the [upstream v6 fix](https://github.com/z-galaxy/zbus/pull/2251).
Run `cargo test --manifest-path vendor/zbus/Cargo.toml --lib header_extensions`.
Remove this directory and the workspace patch when the v5 users move to fixed
releases. Keep both dependency scanners enabled.
