//! Reproducible experiment protocol primitives for Quosep.
//!
//! This crate owns experiment semantics and analysis over recorded observations.
//! It does not execute workloads, persist records, or render reports.

use std::collections::{BTreeMap, BTreeSet};
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;
/// Stable QDB result name for a versioned QExperiment document.
pub const QDB_RESULT_NAME: &str = "quosep.qexperiment.document";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExperimentError {
    EmptyId(&'static str),
    DuplicateId { kind: &'static str, id: String },
    MissingControlArm,
    MissingTreatmentArm,
    UnknownArm(String),
    UnknownWorkload(String),
    UnknownEnvironment(String),
    UnknownTrialForObservation(String),
    DuplicateTrialId(String),
    DuplicateObservationId(String),
    InvalidMetricName,
    InvalidUnit,
    NonFiniteValue,
    MetricUnitMismatch { metric: String, control_unit: String, treatment_unit: String },
    MissingPairedMetric { trial_id: String, metric: String },
    InvalidConfidenceLevel,
    InsufficientSamples { required: usize, actual: usize },
    PairMismatch { control_trial: String, treatment_trial: String, field: &'static str },
    NoMatchedPairs,
    Serialization(String),
    InvalidDocumentFormat,
    UnsupportedSchemaVersion(u32),
    UnsupportedProtocolVersion(u32),
}

impl std::fmt::Display for ExperimentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for ExperimentError {}

fn require_id(kind: &'static str, id: &str) -> Result<(), ExperimentError> {
    if id.trim().is_empty() { Err(ExperimentError::EmptyId(kind)) } else { Ok(()) }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArmRole { Control, Treatment, Reference, Candidate }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arm {
    pub id: String,
    pub name: String,
    pub role: ArmRole,
    /// Opaque, caller-defined configuration fingerprint or canonical descriptor.
    pub configuration: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workload {
    pub id: String,
    pub fingerprint: String,
    pub generator: Option<String>,
    pub parameters: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Environment {
    pub id: String,
    pub host: Option<String>,
    pub operating_system: Option<String>,
    pub runtime: Option<String>,
    pub compiler: Option<String>,
    pub device: Option<String>,
    pub dependency_revisions: BTreeMap<String, String>,
    pub resource_limits: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrialKind { Warmup, Measurement }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trial {
    pub id: String,
    pub arm_id: String,
    pub workload_id: String,
    pub environment_id: String,
    pub seed: Option<u64>,
    pub run_order: u64,
    pub replicate: u64,
    pub kind: TrialKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CorrectnessStatus {
    Passed,
    Failed,
    Unsupported,
    Inconclusive,
    NotEvaluated,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetricValue {
    pub name: String,
    pub value: f64,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    pub id: String,
    pub trial_id: String,
    pub metrics: Vec<MetricValue>,
    pub correctness: CorrectnessStatus,
    pub execution_status: String,
    pub artifact_refs: Vec<ArtifactRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactRef {
    pub system: String,
    pub id: String,
    pub revision: Option<String>,
    pub media_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComparisonKind { Paired, Independent, MultiArm }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comparison {
    pub id: String,
    pub kind: ComparisonKind,
    pub arm_ids: Vec<String>,
    pub metric_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisPlan {
    pub method: String,
    pub confidence_level_basis_points: u16,
    pub include_warmups: bool,
    /// Explicit trial IDs excluded by the protocol; no automatic outlier removal.
    pub excluded_trial_ids: BTreeSet<String>,
}

impl Default for AnalysisPlan {
    fn default() -> Self {
        Self {
            method: "descriptive-v1".into(),
            confidence_level_basis_points: 9500,
            include_warmups: false,
            excluded_trial_ids: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Experiment {
    pub id: String,
    pub protocol_version: u32,
    pub question: String,
    pub hypothesis: Option<String>,
    pub arms: Vec<Arm>,
    pub workloads: Vec<Workload>,
    pub environments: Vec<Environment>,
    pub trials: Vec<Trial>,
    pub observations: Vec<Observation>,
    pub comparisons: Vec<Comparison>,
    pub analysis_plan: AnalysisPlan,
    pub provenance: BTreeMap<String, String>,
}

const DOCUMENT_FORMAT: &str = "quosep.qexperiment";
const DOCUMENT_SCHEMA_VERSION: u32 = 1;

/// Versioned JSON envelope for an experiment record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExperimentDocument {
    pub format: String,
    pub schema_version: u32,
    pub experiment: Experiment,
}

impl Experiment {
    /// Serializes a validated experiment using the current versioned JSON format.
    pub fn to_json(&self) -> Result<String, ExperimentError> {
        self.validate()?;
        let document = ExperimentDocument {
            format: DOCUMENT_FORMAT.into(),
            schema_version: DOCUMENT_SCHEMA_VERSION,
            experiment: self.clone(),
        };
        serde_json::to_string_pretty(&document)
            .map_err(|error| ExperimentError::Serialization(error.to_string()))
    }

    /// Parses a versioned JSON document and validates the contained experiment.
    pub fn from_json(input: &str) -> Result<Self, ExperimentError> {
        let document: ExperimentDocument = serde_json::from_str(input)
            .map_err(|error| ExperimentError::Serialization(error.to_string()))?;
        Self::from_document(document)
    }

    /// Converts this experiment into a JSON value suitable for a QDB result payload.
    ///
    /// Store the returned value with Database::store_result using QDB_RESULT_NAME.
    /// This keeps QExperiment independent of QDB's database driver and runtime.
    pub fn to_qdb_payload(&self) -> Result<serde_json::Value, ExperimentError> {
        self.validate()?;
        let document = ExperimentDocument {
            format: DOCUMENT_FORMAT.into(),
            schema_version: DOCUMENT_SCHEMA_VERSION,
            experiment: self.clone(),
        };
        serde_json::to_value(document)
            .map_err(|error| ExperimentError::Serialization(error.to_string()))
    }

    /// Restores an experiment from the JSON payload returned by QDB.
    pub fn from_qdb_payload(
        payload: &serde_json::Value,
    ) -> Result<Self, ExperimentError> {
        let document: ExperimentDocument = serde_json::from_value(payload.clone())
            .map_err(|error| ExperimentError::Serialization(error.to_string()))?;
        Self::from_document(document)
    }

    fn from_document(document: ExperimentDocument) -> Result<Self, ExperimentError> {
        if document.format != DOCUMENT_FORMAT {
            return Err(ExperimentError::InvalidDocumentFormat);
        }
        if document.schema_version != DOCUMENT_SCHEMA_VERSION {
            return Err(ExperimentError::UnsupportedSchemaVersion(document.schema_version));
        }
        if document.experiment.protocol_version != PROTOCOL_VERSION {
            return Err(ExperimentError::UnsupportedProtocolVersion(
                document.experiment.protocol_version,
            ));
        }
        document.experiment.validate()?;
        Ok(document.experiment)
    }
}

impl Experiment {
    pub fn validate(&self) -> Result<(), ExperimentError> {
        if self.protocol_version != PROTOCOL_VERSION {
            return Err(ExperimentError::UnsupportedProtocolVersion(
                self.protocol_version,
            ));
        }
        require_id("experiment", &self.id)?;
        let mut arms = BTreeSet::<String>::new();
        for arm in &self.arms {
            require_id("arm", &arm.id)?;
            if !arms.insert(arm.id.clone()) {
                return Err(ExperimentError::DuplicateId { kind: "arm", id: arm.id.clone() });
            }
        }
        let mut workloads = BTreeSet::<String>::new();
        for workload in &self.workloads {
            require_id("workload", &workload.id)?;
            if !workloads.insert(workload.id.clone()) {
                return Err(ExperimentError::DuplicateId { kind: "workload", id: workload.id.clone() });
            }
        }
        let mut environments = BTreeSet::<String>::new();
        for environment in &self.environments {
            require_id("environment", &environment.id)?;
            if !environments.insert(environment.id.clone()) {
                return Err(ExperimentError::DuplicateId { kind: "environment", id: environment.id.clone() });
            }
        }
        let mut trial_ids = BTreeSet::<String>::new();
        for trial in &self.trials {
            require_id("trial", &trial.id)?;
            if !trial_ids.insert(trial.id.clone()) { return Err(ExperimentError::DuplicateTrialId(trial.id.clone())); }
            if !arms.contains(&trial.arm_id) { return Err(ExperimentError::UnknownArm(trial.arm_id.clone())); }
            if !workloads.contains(&trial.workload_id) { return Err(ExperimentError::UnknownWorkload(trial.workload_id.clone())); }
            if !environments.contains(&trial.environment_id) {
                return Err(ExperimentError::UnknownEnvironment(trial.environment_id.clone()));
            }
        }
        let mut observation_ids = BTreeSet::new();
        for observation in &self.observations {
            require_id("observation", &observation.id)?;
            if !observation_ids.insert(&observation.id) {
                return Err(ExperimentError::DuplicateObservationId(observation.id.clone()));
            }
            if !trial_ids.contains(&observation.trial_id) {
                return Err(ExperimentError::UnknownTrialForObservation(observation.trial_id.clone()));
            }
            for metric in &observation.metrics {
                if metric.name.trim().is_empty() { return Err(ExperimentError::InvalidMetricName); }
                if metric.unit.trim().is_empty() { return Err(ExperimentError::InvalidUnit); }
                if !metric.value.is_finite() { return Err(ExperimentError::NonFiniteValue); }
            }
        }
        for comparison in &self.comparisons {
            require_id("comparison", &comparison.id)?;
            for arm_id in &comparison.arm_ids {
                if !arms.contains(arm_id) { return Err(ExperimentError::UnknownArm(arm_id.clone())); }
            }
            if comparison.arm_ids.len() < 2 { return Err(ExperimentError::MissingTreatmentArm); }
            match comparison.kind {
                ComparisonKind::Paired => {
                    if !comparison.arm_ids.iter().any(|id| self.arms.iter().any(|a| &a.id == id && a.role == ArmRole::Control)) {
                        return Err(ExperimentError::MissingControlArm);
                    }
                    if !comparison.arm_ids.iter().any(|id| self.arms.iter().any(|a| &a.id == id && a.role != ArmRole::Control)) {
                        return Err(ExperimentError::MissingTreatmentArm);
                    }
                    validate_pairs(self, comparison)?;
                }
                ComparisonKind::Independent | ComparisonKind::MultiArm => {}
            }
        }
        if self.analysis_plan.confidence_level_basis_points == 0
            || self.analysis_plan.confidence_level_basis_points >= 10000 {
            return Err(ExperimentError::InvalidConfidenceLevel);
        }
        Ok(())
    }

    /// Computes per-replicate control-minus-treatment differences for a paired comparison.
    /// Positive values therefore indicate a lower treatment metric when the metric is a cost.
    pub fn paired_summary(
        &self,
        comparison_id: &str,
        treatment_arm_id: &str,
        metric_name: &str,
    ) -> Result<PairedSummary, ExperimentError> {
        self.validate()?;
        let comparison = self.comparisons.iter().find(|c| c.id == comparison_id)
            .ok_or_else(|| ExperimentError::DuplicateId {
                kind: "unknown comparison", id: comparison_id.to_owned()
            })?;
        if comparison.kind != ComparisonKind::Paired || !comparison.metric_names.iter().any(|m| m == metric_name) {
            return Err(ExperimentError::MissingTreatmentArm);
        }
        let control_id = comparison.arm_ids.iter().find(|id| {
            self.arms.iter().any(|arm| &arm.id == *id && arm.role == ArmRole::Control)
        }).ok_or(ExperimentError::MissingControlArm)?;
        let mut differences = Vec::new();
        let mut percent_changes = Vec::new();
        let mut control_unit: Option<String> = None;

        if !comparison.arm_ids.iter().any(|id| id == treatment_arm_id) || treatment_arm_id == control_id {
            return Err(ExperimentError::UnknownArm(treatment_arm_id.into()));
        }

        for control_trial in self.trials.iter().filter(|trial| {
            &trial.arm_id == control_id
                && trial.kind == TrialKind::Measurement
                && !self.analysis_plan.excluded_trial_ids.contains(&trial.id)
        }) {
            let treatment_trial = self.trials.iter().find(|trial| {
                trial.arm_id == treatment_arm_id
                    && trial.workload_id == control_trial.workload_id
                    && trial.replicate == control_trial.replicate
                    && trial.kind == TrialKind::Measurement
                    && !self.analysis_plan.excluded_trial_ids.contains(&trial.id)
            }).ok_or(ExperimentError::NoMatchedPairs)?;

            let control_observation = self.observations.iter().find(|observation| observation.trial_id == control_trial.id);
            let treatment_observation = self.observations.iter().find(|observation| observation.trial_id == treatment_trial.id);
            let (Some(control_observation), Some(treatment_observation)) = (control_observation, treatment_observation) else {
                continue;
            };
            if control_observation.correctness != CorrectnessStatus::Passed
                || treatment_observation.correctness != CorrectnessStatus::Passed {
                continue;
            }
            let control_metric = control_observation.metrics.iter().find(|metric| metric.name == metric_name)
                .ok_or_else(|| ExperimentError::MissingPairedMetric { trial_id: control_trial.id.clone(), metric: metric_name.into() })?;
            let treatment_metric = treatment_observation.metrics.iter().find(|metric| metric.name == metric_name)
                .ok_or_else(|| ExperimentError::MissingPairedMetric { trial_id: treatment_trial.id.clone(), metric: metric_name.into() })?;
            if control_metric.unit != treatment_metric.unit {
                return Err(ExperimentError::MetricUnitMismatch {
                    metric: metric_name.into(),
                    control_unit: control_metric.unit.clone(),
                    treatment_unit: treatment_metric.unit.clone(),
                });
            }
            if control_unit.as_ref().is_some_and(|unit| unit != &control_metric.unit) {
                return Err(ExperimentError::MetricUnitMismatch {
                    metric: metric_name.into(),
                    control_unit: control_unit.unwrap(),
                    treatment_unit: control_metric.unit.clone(),
                });
            }
            control_unit = Some(control_metric.unit.clone());
            let difference = control_metric.value - treatment_metric.value;
            differences.push(difference);
            if control_metric.value != 0.0 {
                percent_changes.push((difference / control_metric.value) * 100.0);
            }
        }
        let difference_summary = MetricSummary::from_values(differences)?;
        let percent_change_summary = if percent_changes.is_empty() {
            None
        } else {
            Some(MetricSummary::from_values(percent_changes)?)
        };
        let standard_deviation = difference_summary.sample_standard_deviation;
        let (mean_difference_ci_95, cohens_dz) = match standard_deviation {
            Some(sd) if sd > 0.0 => {
                let critical = student_t_critical_95(difference_summary.count - 1);
                let margin = critical * sd / (difference_summary.count as f64).sqrt();
                (
                    Some(ConfidenceInterval {
                        confidence_level_basis_points: 9500,
                        lower: difference_summary.mean - margin,
                        upper: difference_summary.mean + margin,
                    }),
                    Some(difference_summary.mean / sd),
                )
            }
            Some(_) => (
                Some(ConfidenceInterval {
                    confidence_level_basis_points: 9500,
                    lower: difference_summary.mean,
                    upper: difference_summary.mean,
                }),
                None,
            ),
            None => (None, None),
        };
        Ok(PairedSummary {
            metric_name: metric_name.into(),
            unit: control_unit.unwrap_or_default(),
            matched_pairs: difference_summary.count,
            control_minus_treatment: difference_summary,
            percent_change: percent_change_summary,
            mean_difference_ci_95,
            cohens_dz,
        })
    }

    pub fn summarize(&self, metric_name: &str, arm_id: &str) -> Result<MetricSummary, ExperimentError> {
        self.validate()?;
        let mut values = Vec::new();
        for observation in &self.observations {
            let trial = self.trials.iter().find(|t| t.id == observation.trial_id).expect("validated trial");
            if trial.arm_id != arm_id || self.analysis_plan.excluded_trial_ids.contains(&trial.id) { continue; }
            if !self.analysis_plan.include_warmups && trial.kind == TrialKind::Warmup { continue; }
            if observation.correctness != CorrectnessStatus::Passed { continue; }
            for metric in &observation.metrics {
                if metric.name == metric_name { values.push(metric.value); }
            }
        }
        MetricSummary::from_values(values)
    }
}

fn validate_pairs(experiment: &Experiment, comparison: &Comparison) -> Result<(), ExperimentError> {
    let control_id = comparison.arm_ids.iter().find(|id| {
        experiment.arms.iter().any(|a| &a.id == *id && a.role == ArmRole::Control)
    }).ok_or(ExperimentError::MissingControlArm)?;
    let treatment_ids: Vec<&String> = comparison.arm_ids.iter().filter(|id| *id != control_id).collect();
    let control_trials: Vec<&Trial> = experiment.trials.iter().filter(|t| &t.arm_id == control_id && t.kind == TrialKind::Measurement).collect();
    if control_trials.is_empty() { return Err(ExperimentError::NoMatchedPairs); }
    for treatment_id in treatment_ids {
        let treatment_trials: Vec<&Trial> = experiment.trials.iter().filter(|t| &t.arm_id == treatment_id && t.kind == TrialKind::Measurement).collect();
        for control in &control_trials {
            let Some(treatment) = treatment_trials.iter().find(|t| t.workload_id == control.workload_id && t.replicate == control.replicate) else {
                return Err(ExperimentError::NoMatchedPairs);
            };
            for (field, equal) in [
                ("seed", control.seed == treatment.seed),
                ("environment", control.environment_id == treatment.environment_id),
            ] {
                if !equal {
                    return Err(ExperimentError::PairMismatch {
                        control_trial: control.id.clone(), treatment_trial: treatment.id.clone(), field,
                    });
                }
            }
        }
    }
    Ok(())
}

/// Confidence interval for a scalar estimate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfidenceInterval {
    pub confidence_level_basis_points: u16,
    pub lower: f64,
    pub upper: f64,
}

fn student_t_critical_95(degrees_of_freedom: usize) -> f64 {
    const VALUES: [f64; 30] = [
        12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228,
        2.201, 2.179, 2.160, 2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086,
        2.080, 2.074, 2.069, 2.064, 2.060, 2.056, 2.052, 2.048, 2.045, 2.042,
    ];
    if degrees_of_freedom == 0 {
        f64::NAN
    } else if degrees_of_freedom <= VALUES.len() {
        VALUES[degrees_of_freedom - 1]
    } else {
        1.96
    }
}

/// Summary of paired control-minus-treatment effects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairedSummary {
    pub metric_name: String,
    pub unit: String,
    pub matched_pairs: usize,
    pub control_minus_treatment: MetricSummary,
    /// Percentage reduction relative to control; omitted for zero-valued controls.
    pub percent_change: Option<MetricSummary>,
    /// Approximate 95% Student-t confidence interval for the mean paired difference.
    pub mean_difference_ci_95: Option<ConfidenceInterval>,
    /// Paired Cohen's d (mean difference divided by sample standard deviation).
    pub cohens_dz: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetricSummary {
    pub count: usize,
    pub mean: f64,
    pub median: f64,
    pub sample_variance: Option<f64>,
    pub sample_standard_deviation: Option<f64>,
    pub min: f64,
    pub max: f64,
}

impl MetricSummary {
    pub fn from_values(mut values: Vec<f64>) -> Result<Self, ExperimentError> {
        if values.iter().any(|v| !v.is_finite()) { return Err(ExperimentError::NonFiniteValue); }
        if values.is_empty() { return Err(ExperimentError::InsufficientSamples { required: 1, actual: 0 }); }
        values.sort_by(f64::total_cmp);
        let count = values.len();
        let mean = values.iter().sum::<f64>() / count as f64;
        let median = if count.is_multiple_of(2) {
            (values[count / 2 - 1] + values[count / 2]) / 2.0
        } else { values[count / 2] };
        let sample_variance = if count > 1 {
            Some(values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (count - 1) as f64)
        } else { None };
        Ok(Self {
            count, mean, median, sample_variance,
            sample_standard_deviation: sample_variance.map(f64::sqrt),
            min: values[0], max: values[count - 1],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Experiment {
        Experiment {
            id: "exp-1".into(), protocol_version: PROTOCOL_VERSION,
            question: "Does treatment reduce latency?".into(), hypothesis: None,
            arms: vec![
                Arm { id: "control".into(), name: "Control".into(), role: ArmRole::Control, configuration: "baseline".into() },
                Arm { id: "candidate".into(), name: "Candidate".into(), role: ArmRole::Treatment, configuration: "optimized".into() },
            ],
            workloads: vec![Workload { id: "w1".into(), fingerprint: "sha256:abc".into(), generator: None, parameters: BTreeMap::new() }],
            environments: vec![Environment { id: "env1".into(), host: None, operating_system: None, runtime: None, compiler: None, device: None, dependency_revisions: BTreeMap::new(), resource_limits: BTreeMap::new() }],
            trials: vec![
                Trial { id: "c1".into(), arm_id: "control".into(), workload_id: "w1".into(), environment_id: "env1".into(), seed: Some(7), run_order: 1, replicate: 1, kind: TrialKind::Measurement },
                Trial { id: "t1".into(), arm_id: "candidate".into(), workload_id: "w1".into(), environment_id: "env1".into(), seed: Some(7), run_order: 2, replicate: 1, kind: TrialKind::Measurement },
            ],
            observations: vec![
                Observation { id: "o1".into(), trial_id: "c1".into(), metrics: vec![MetricValue { name: "latency".into(), value: 10.0, unit: "ms".into() }], correctness: CorrectnessStatus::Passed, execution_status: "completed".into(), artifact_refs: vec![] },
                Observation { id: "o2".into(), trial_id: "t1".into(), metrics: vec![MetricValue { name: "latency".into(), value: 8.0, unit: "ms".into() }], correctness: CorrectnessStatus::Passed, execution_status: "completed".into(), artifact_refs: vec![] },
            ],
            comparisons: vec![Comparison { id: "cmp1".into(), kind: ComparisonKind::Paired, arm_ids: vec!["control".into(), "candidate".into()], metric_names: vec!["latency".into()] }],
            analysis_plan: AnalysisPlan::default(), provenance: BTreeMap::new(),
        }
    }

    #[test]
    fn qdb_payload_round_trip_preserves_experiment() {
        let experiment = fixture();
        let payload = experiment.to_qdb_payload().unwrap();
        let restored = Experiment::from_qdb_payload(&payload).unwrap();
        assert_eq!(restored, experiment);
        assert_eq!(QDB_RESULT_NAME, "quosep.qexperiment.document");
    }

    #[test]
    fn qdb_payload_import_rejects_wrong_format() {
        let mut payload = fixture().to_qdb_payload().unwrap();
        payload["format"] = serde_json::Value::String("other.format".into());
        assert_eq!(
            Experiment::from_qdb_payload(&payload),
            Err(ExperimentError::InvalidDocumentFormat)
        );
    }

    #[test]
    fn json_export_rejects_unsupported_protocol_version() {
        let mut experiment = fixture();
        experiment.protocol_version = PROTOCOL_VERSION + 1;
        assert_eq!(
            experiment.to_json(),
            Err(ExperimentError::UnsupportedProtocolVersion(PROTOCOL_VERSION + 1))
        );
    }

    #[test]
    fn json_round_trip_preserves_experiment() {
        let experiment = fixture();
        let json = experiment.to_json().unwrap();
        let restored = Experiment::from_json(&json).unwrap();
        assert_eq!(restored, experiment);
    }

    #[test]
    fn json_import_rejects_unknown_schema_version() {
        let json = fixture().to_json().unwrap().replace(
            "\"schema_version\": 1",
            "\"schema_version\": 2",
        );
        assert_eq!(
            Experiment::from_json(&json),
            Err(ExperimentError::UnsupportedSchemaVersion(2))
        );
    }

    #[test]
    fn json_import_rejects_invalid_experiment_data() {
        let json = fixture().to_json().unwrap().replace(
            "\"id\": \"exp-1\"",
            "\"id\": \"\"",
        );
        assert!(matches!(
            Experiment::from_json(&json),
            Err(ExperimentError::EmptyId("experiment"))
        ));
    }

    #[test]
    fn validates_a_paired_experiment() { assert_eq!(fixture().validate(), Ok(())); }

    #[test]
    fn rejects_mismatched_pair_seed() {
        let mut experiment = fixture();
        experiment.trials[1].seed = Some(8);
        assert!(matches!(experiment.validate(), Err(ExperimentError::PairMismatch { field: "seed", .. })));
    }

    #[test]
    fn rejects_non_finite_observations() {
        let mut experiment = fixture();
        experiment.observations[0].metrics[0].value = f64::NAN;
        assert_eq!(experiment.validate(), Err(ExperimentError::NonFiniteValue));
    }

    #[test]
    fn summarizes_without_dropping_extreme_values() {
        let summary = MetricSummary::from_values(vec![1.0, 2.0, 100.0]).unwrap();
        assert_eq!(summary.count, 3);
        assert_eq!(summary.median, 2.0);
        assert_eq!(summary.max, 100.0);
    }

    #[test]
    fn paired_summary_includes_confidence_interval_and_effect_size() {
        let mut experiment = fixture();
        experiment.trials.extend([
            Trial { id: "c2".into(), arm_id: "control".into(), workload_id: "w1".into(), environment_id: "env1".into(), seed: Some(9), run_order: 3, replicate: 2, kind: TrialKind::Measurement },
            Trial { id: "t2".into(), arm_id: "candidate".into(), workload_id: "w1".into(), environment_id: "env1".into(), seed: Some(9), run_order: 4, replicate: 2, kind: TrialKind::Measurement },
        ]);
        experiment.observations.extend([
            Observation { id: "o3".into(), trial_id: "c2".into(), metrics: vec![MetricValue { name: "latency".into(), value: 12.0, unit: "ms".into() }], correctness: CorrectnessStatus::Passed, execution_status: "completed".into(), artifact_refs: vec![] },
            Observation { id: "o4".into(), trial_id: "t2".into(), metrics: vec![MetricValue { name: "latency".into(), value: 9.0, unit: "ms".into() }], correctness: CorrectnessStatus::Passed, execution_status: "completed".into(), artifact_refs: vec![] },
        ]);
        let result = experiment.paired_summary("cmp1", "candidate", "latency").unwrap();
        assert_eq!(result.matched_pairs, 2);
        assert!(result.mean_difference_ci_95.is_some());
        assert!(result.cohens_dz.is_some());
    }

    #[test]
    fn excludes_non_passing_correctness_from_performance_summary() {
        let mut experiment = fixture();
        experiment.observations[1].correctness = CorrectnessStatus::Inconclusive;
        assert!(matches!(
            experiment.summarize("latency", "candidate"),
            Err(ExperimentError::InsufficientSamples { required: 1, actual: 0 })
        ));
    }
}
