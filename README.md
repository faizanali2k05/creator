# cargo-build-doctor

Evidence-based diagnostics for slow Rust builds.

`cargo-build-doctor` combines Cargo's resolved dependency graph with its stable
HTML timing report. It reports where time was observed, computes an approximate
dependency critical path, and makes only recommendations supported by those
measurements.

## Install

```console
cargo install cargo-build-doctor
```

## Use

Run a build and diagnose it:

```console
cargo build-doctor
cargo build-doctor -- --release --all-targets
```

Inspect or reuse data:

```console
cargo build-doctor analyze target/cargo-timings/cargo-timing.html
cargo build-doctor deps
cargo build-doctor features
cargo build-doctor analyze target/cargo-timings/cargo-timing.html --json > before.json
cargo build-doctor compare before.json after.json
```

CI policies return exit code `3` when exceeded (operational errors return `2`):

```console
cargo build-doctor --json --fail-if-build-time-over 90
cargo build-doctor compare before.json after.json --fail-if-regression-percent 10
```

`--fail-if-build-time-over` is measured in seconds. JSON reports have a
`schema_version`; version 1 is the compatibility contract for consumers.

## What it can prove

Stable Cargo timings expose compilation-unit wall time, build-script units, and
proc-macro crate compilation. They do not expose time spent expanding each
macro or prove that an activated feature is unused. The doctor states these
limits explicitly and recommends an audit instead of claiming speculative
savings. See [the architecture](docs/architecture.md) for the pipeline and
data semantics.

## Development

```console
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo test --doc --all-features
cargo build --examples --all-features
cargo bench --no-run
```

Licensed under either Apache-2.0 or MIT, at your option.

