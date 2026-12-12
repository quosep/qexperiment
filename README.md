# QExperiment

QExperiment is Quosep's shared protocol for reproducible experiments. It models experimental conditions and recorded evidence, validates comparison semantics, and computes descriptive summaries over raw observations.

## Status

**Implemented:** the initial Rust library models experiments, arms, workloads, environments, trials, observations, comparisons, analysis plans, and artifact references. It validates identifiers and references, paired control/treatment matching by workload and replicate, seed/environment consistency, finite metric values, and confidence-level configuration. It computes count, mean, median, sample variance, sample standard deviation, minimum, and maximum. Paired comparisons can calculate per-replicate control-minus-treatment differences, percentage change, an approximate 95% Student-t confidence interval for the mean difference, and paired Cohen's d (dz) when the sample standard deviation is non-zero.

**Not implemented yet:** workload execution, scheduling, randomized run-order generation, automatic persistence, QDB integration, QReport integration, component adapters, configurable confidence intervals, standardized effect sizes beyond paired Cohen's dz, hypothesis tests, and distributed execution. The current paired interval is fixed at 95%; for more than 30 degrees of freedom it uses the large-sample 1.96 critical-value approximation. The library analyzes recorded observations; it does not execute QOpt, QShrink, QSim, or QPlanner. JSON export/import uses a QExperiment SemVer-governed envelope (`format` and `qexperiment_version`) and validates both the document and contained experiment.

Correctness outcomes are explicit. Performance summaries include only observations marked `Passed`; unsupported, failed, inconclusive, and unevaluated observations remain in the raw model and are not silently treated as successful measurements. Warm-ups and explicitly excluded trial IDs follow the analysis plan. No automatic outlier removal is performed.

## Quick start

Once the crate is published, add it from crates.io:

```toml
[dependencies]
quosep-qexperiment = "0.2"
```

Until then, use the repository's Git dependency for development.

Construct an `Experiment` with its arms, workload and environment snapshots, trials, observations, and comparisons, then call:

```rust
experiment.validate()?;
let summary = experiment.summarize("wall_time", "optimized")?;
let paired = experiment.paired_summary("before-after", "optimized", "wall_time")?;
```

Use `experiment.to_json()?` to export a validated versioned document and `Experiment::from_json(&json)?` to import and validate it. Incompatible QExperiment SemVer values are rejected. See the crate documentation for the complete public model.

## QDB integration

QExperiment does not depend on QDB or a database runtime. It exposes a small
payload adapter for QDB's append-only JSON result records:

```rust
use quosep_qexperiment::{Experiment, QDB_RESULT_NAME};

// Create or retrieve the QDB experiment and a run used to archive this
// QExperiment document, then persist the SemVer-governed payload.
let payload = experiment.to_qdb_payload()?;
db.store_result(&run.id, QDB_RESULT_NAME, &payload).await?;

// Later, load the named result and restore the validated experiment.
let records = db.results_named(&run.id, QDB_RESULT_NAME).await?;
let restored = Experiment::from_qdb_payload(&records[0].payload)?;
```

The QDB experiment/run are the storage container; the QExperiment document
remains the authoritative experimental protocol, including its arms, workloads,
environments, trials, observations, comparisons, and analysis plan. The QDB
result record's ID and timestamps are QDB metadata and are not injected into or
used to mutate the QExperiment document. Multiple snapshots can be appended
under the same run; consumers should select the intended result record rather
than assuming a name is unique.

The stable result name is `quosep.qexperiment.document`. Its payload is the
same versioned envelope used by JSON export/import (`format`,
`qexperiment_version`, and `experiment`). Import revalidates the envelope and
the complete experiment. QExperiment deliberately does not open connections,
create QDB experiments/runs, or manage QDB transactions.

## Validation

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
```

See the protocol design: https://github.com/quosep/docs/blob/main/specifications/qexperiment.md
