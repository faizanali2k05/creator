use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceModel {
    pub workspace_root: PathBuf,
    pub target_directory: PathBuf,
    pub packages: Vec<PackageNode>,
    pub edges: Vec<DependencyEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageNode {
    pub id: String,
    pub name: String,
    pub version: String,
    pub workspace_member: bool,
    pub features: Vec<String>,
    pub targets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyEdge {
    pub package: String,
    pub dependency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CrateTiming {
    pub name: String,
    pub version: Option<String>,
    pub target: String,
    pub mode: String,
    pub start_seconds: f64,
    pub duration_seconds: f64,
    pub rmeta_seconds: Option<f64>,
}

impl CrateTiming {
    #[must_use]
    pub fn is_build_script(&self) -> bool {
        self.target.contains("build-script") || self.mode.contains("run-custom-build")
    }

    #[must_use]
    pub fn is_proc_macro(&self) -> bool {
        self.target.contains("proc-macro")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimingData {
    pub wall_time_seconds: f64,
    pub units: Vec<CrateTiming>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildSummary {
    pub total_build_time_seconds: f64,
    pub summed_unit_time_seconds: f64,
    pub critical_path_seconds: f64,
    pub build_script_time_seconds: f64,
    pub proc_macro_time_seconds: f64,
    pub workspace_root: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageAnalysis {
    pub id: String,
    pub name: String,
    pub version: String,
    pub duration_seconds: f64,
    pub dependency_fan_out: usize,
    pub dependent_fan_out: usize,
    pub activated_features: Vec<String>,
    pub workspace_member: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateDependency {
    pub name: String,
    pub versions: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "UPPERCASE")]
pub enum Severity {
    Low,
    Medium,
    High,
    Critical,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", format!("{self:?}").to_uppercase())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recommendation {
    pub id: String,
    pub severity: Severity,
    pub title: String,
    pub action: String,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisReport {
    pub schema_version: u32,
    pub generated_by: String,
    pub summary: BuildSummary,
    pub packages: Vec<PackageAnalysis>,
    pub duplicate_dependencies: Vec<DuplicateDependency>,
    pub recommendations: Vec<Recommendation>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub notes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonReport {
    pub schema_version: u32,
    pub before_seconds: f64,
    pub after_seconds: f64,
    pub change_seconds: f64,
    pub change_percent: f64,
    pub regressions: Vec<PackageDelta>,
    pub improvements: Vec<PackageDelta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageDelta {
    pub package: String,
    pub before_seconds: f64,
    pub after_seconds: f64,
    pub change_seconds: f64,
    pub change_percent: Option<f64>,
}
