# Architecture

`cargo-build-doctor` turns Cargo metadata and build timing evidence into an
explainable diagnosis. Its core rule is that every recommendation must cite the
observation that caused it; absence of evidence never becomes an optimization
claim.

## Data model

The stable, machine-readable boundary is `AnalysisReport` (`schema_version: 1`).
It contains:

- `BuildSummary`: elapsed compilation time, summed unit time, critical-path
  time, and the analyzed workspace root.
- `CrateTiming`: a Cargo compilation unit (package name/version, target kind,
  mode, start, duration, optional rustc-metadata completion time).
- `DependencyNode` and `DependencyEdge`: the resolved Cargo dependency DAG,
  including active features and workspace membership.
- `DuplicateDependency`: one package name resolved to multiple versions.
- `Recommendation`: severity, stable rule identifier, concise action, and a
  list of concrete evidence strings.

Durations are represented as seconds (`f64`) at input boundaries and converted
to integer microseconds for graph calculations. This avoids floating-point
ordering errors while preserving Cargo report precision.

## Analysis pipeline

```text
Cargo.toml
   | cargo metadata (stable)
   v
WorkspaceModel -----------+
                          | join by package name/version
Cargo timing HTML/JSON ---+
                          v
                    EvidenceModel
                     /     |     \
                    v      v      v
              critical   graph   rules
                path     metrics engine
                    \      |      /
                     v     v     v
                     AnalysisReport
                       /        \
                 terminal       JSON/CI
```

1. `cargo` loads `cargo metadata --format-version 1` through
   `cargo_metadata`, including the resolve graph and activated features.
2. For a live diagnosis, Cargo is invoked with stable `--timings`; the emitted
   `target/cargo-timings/cargo-timing.html` is parsed. `analyze` also accepts
   that HTML or a previous native JSON report.
3. `model` normalizes both sources. Unknown timing fields are tolerated so the
   parser remains compatible with future Cargo releases.
4. `analyzer` calculates summed crate/build-script/proc-macro costs, fan-out,
   duplicates, workspace propagation, and the longest observed dependency
   path. Timing edges are used only when both endpoints can be identified.
5. `recommendations` applies conservative, deterministic rules. Each emitted
   recommendation includes its measurements and never labels a feature
   "unused"—Cargo metadata proves activation, not source-level use.
6. `report` renders either stable JSON or a human-oriented terminal report.
   CI threshold failures use a distinct exit code after still printing the
   complete report.

## Timing semantics and limitations

Stable Cargo exposes wall-clock timing through its HTML report. The doctor
reports both wall time and summed unit time because parallel builds make them
different. Critical path is calculated from observed unit durations over the
resolved dependency DAG; where Cargo unit-to-package matching is ambiguous,
the tool excludes that edge and says so rather than guessing.

Proc-macro and build-script time are observable as Cargo target kinds and are
reported separately. Macro expansion time inside a consuming crate is not
observable on stable Rust, so the core tool does not attribute it. A future
nightly feature may add `-Z timings`/self-profile importers behind a Cargo
feature without changing schema version 1.

Feature data describes activated features and unusually broad feature sets.
It cannot prove features are unused; recommendations therefore suggest an
audit and show the exact activation evidence.

## Module boundaries

- `cli`: argument parsing, Cargo-subcommand compatibility, and orchestration.
- `cargo`: metadata loading, stable Cargo execution, and timing import.
- `model`: serializable input/output types and schema version.
- `analyzer`: pure graph calculations and comparisons.
- `recommendations`: evidence-gated diagnostic rules.
- `report`: terminal and JSON renderers.

All analysis functions are deterministic and side-effect free. Process and
filesystem access is isolated in `cargo`, allowing unit, fixture, snapshot, and
benchmark tests to use captured inputs.

## Failure model

Errors include an operation and a suggested correction (for example, the
manifest path Cargo failed to read or where a timing report was expected).
Malformed reports identify the unsupported/missing section. Cargo subprocess
failures retain Cargo's exit status and stderr. Broken pipes are treated as a
successful early consumer exit.

