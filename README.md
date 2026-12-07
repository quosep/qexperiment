# QExperiment

QExperiment is Quosep's shared protocol for reproducible experiments. It models experimental conditions and recorded evidence, validates comparison semantics, and computes descriptive summaries over raw observations.

## Status

**Implemented:** the initial Rust library models experiments, arms, workloads, environments, trials, observations, comparisons, analysis plans, and artifact references. It validates identifiers and references, paired control/treatment matching by workload and replicate, seed/environment consistency, finite metric values, and confidence-level configuration. It computes count, mean, median, sample variance, sample standard deviation, minimum, and maximum. Paired comparisons can calculate per-replicate control-minus-treatment differences, percentage change, an approximate 95% Student-t confidence interval for the mean difference, and paired Cohen's d (dz) when the sample standard deviation is non-zero.

**Not implemented yet:** workload execution, scheduling, randomized run-order generation, automatic persistence, QDB integration, QReport integration, component adapters, configurable confidence intervals, standardized effect sizes beyond paired Cohen's dz, hypothesis tests, and distributed execution. The current paired interval is fixed at 95%; for more than 30 degrees of freedom it uses the large-sample 1.96 critical-value approximation. The library analyzes recorded observations; it does not execute QOpt, QShrink, QSim, or QPlanner. JSON export/import uses a versioned envelope (`format` and `schema_version`) and validates both the document and contained experiment.

Correctness outcomes are explicit. Performance summaries include only observations marked `Passed`; unsupported, failed, inconclusive, and unevaluated observations remain in the raw model and are not silently treated as successful measurements. Warm-ups and explicitly excluded trial IDs follow the analysis plan. No automatic outlier removal is performed.

## Quick start

Add the crate from Git:

```toml
[dependencies]
quosep-qexperiment = { git = "https://github.com/quosep/qexperiment" }
```

Construct an `Experiment` with its arms, workload and environment snapshots, trials, observations, and comparisons, then call:

```rust
experiment.validate()?;
let summary = experiment.summarize("wall_time", "optimized")?;\nlet paired = experiment.paired_summary("before-after", "optimized", "wall_time")?;
```

Use `experiment.to_json()?` to export a validated versioned document and `Experiment::from_json(&json)?` to import and validate it. Unknown document schema versions and unsupported protocol versions are rejected. See the crate documentation for the complete public model.

## Validation

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
```

See the protocol design: https://github.com/quosep/docs/blob/main/specifications/qexperiment.md
