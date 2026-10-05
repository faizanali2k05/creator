mod compare;
mod graph;

pub use compare::compare_reports;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::model::{
    AnalysisReport, BuildSummary, DuplicateDependency, PackageAnalysis, TimingData, WorkspaceModel,
    SCHEMA_VERSION,
};
use crate::recommendations::generate_recommendations;

#[must_use]
pub fn analyze(workspace: &WorkspaceModel, timing: &TimingData) -> AnalysisReport {
    let mut durations: HashMap<String, f64> = HashMap::new();
    for unit in &timing.units {
        if let Some(package) = match_timing(workspace, &unit.name, unit.version.as_deref()) {
            *durations.entry(package.id.clone()).or_default() += unit.duration_seconds;
        }
    }

    let dependency_counts: HashMap<&str, usize> =
        workspace
            .edges
            .iter()
            .fold(HashMap::new(), |mut counts, edge| {
                *counts.entry(edge.package.as_str()).or_default() += 1;
                counts
            });
    let dependent_counts: HashMap<&str, usize> =
        workspace
            .edges
            .iter()
            .fold(HashMap::new(), |mut counts, edge| {
                *counts.entry(edge.dependency.as_str()).or_default() += 1;
                counts
            });

    let mut packages = workspace
        .packages
        .iter()
        .map(|package| PackageAnalysis {
            id: package.id.clone(),
            name: package.name.clone(),
            version: package.version.clone(),
            duration_seconds: durations.get(&package.id).copied().unwrap_or(0.0),
            dependency_fan_out: dependency_counts
                .get(package.id.as_str())
                .copied()
                .unwrap_or(0),
            dependent_fan_out: dependent_counts
                .get(package.id.as_str())
                .copied()
                .unwrap_or(0),
            activated_features: package.features.clone(),
            workspace_member: package.workspace_member,
        })
        .collect::<Vec<_>>();
    packages.sort_by(|left, right| {
        right
            .duration_seconds
            .total_cmp(&left.duration_seconds)
            .then_with(|| left.name.cmp(&right.name))
    });

    let mut versions: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for package in &workspace.packages {
        versions
            .entry(&package.name)
            .or_default()
            .insert(&package.version);
    }
    let duplicate_dependencies = versions
        .into_iter()
        .filter(|(_, versions)| versions.len() > 1)
        .map(|(name, versions)| DuplicateDependency {
            name: name.to_owned(),
            versions: versions.into_iter().map(str::to_owned).collect(),
        })
        .collect::<Vec<_>>();

    let summary = BuildSummary {
        total_build_time_seconds: timing.wall_time_seconds,
        summed_unit_time_seconds: timing.units.iter().map(|unit| unit.duration_seconds).sum(),
        critical_path_seconds: graph::critical_path(workspace, &durations),
        build_script_time_seconds: timing
            .units
            .iter()
            .filter(|unit| unit.is_build_script())
            .map(|unit| unit.duration_seconds)
            .fold(0.0, |sum, duration| sum + duration),
        proc_macro_time_seconds: timing
            .units
            .iter()
            .filter(|unit| is_proc_macro_unit(workspace, unit))
            .map(|unit| unit.duration_seconds)
            .fold(0.0, |sum, duration| sum + duration),
        workspace_root: workspace.workspace_root.clone(),
    };
    let recommendations = generate_recommendations(&summary, &packages, &duplicate_dependencies);
    let mut notes = BTreeMap::new();
    notes.insert("timing_source".to_owned(), timing.source.clone());
    notes.insert(
        "proc_macro_scope".to_owned(),
        "proc-macro crate compilation only; stable Cargo cannot measure expansion time".to_owned(),
    );
    AnalysisReport {
        schema_version: SCHEMA_VERSION,
        generated_by: format!("cargo-build-doctor {}", env!("CARGO_PKG_VERSION")),
        summary,
        packages,
        duplicate_dependencies,
        recommendations,
        notes,
    }
}

fn is_proc_macro_unit(workspace: &WorkspaceModel, unit: &crate::model::CrateTiming) -> bool {
    unit.is_proc_macro()
        || match_timing(workspace, &unit.name, unit.version.as_deref())
            .is_some_and(|package| package.targets.iter().any(|target| target == "proc-macro"))
}

fn match_timing<'a>(
    workspace: &'a WorkspaceModel,
    name: &str,
    version: Option<&str>,
) -> Option<&'a crate::model::PackageNode> {
    let normalized_name = name.replace('_', "-");
    let mut matches = workspace
        .packages
        .iter()
        .filter(|package| package.name == name || package.name == normalized_name);
    if let Some(version) = version {
        matches.find(|package| package.version == version)
    } else {
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::model::{CrateTiming, DependencyEdge, PackageNode};

    pub(crate) fn fixture() -> (WorkspaceModel, TimingData) {
        let packages = vec![
            PackageNode {
                id: "app".into(),
                name: "app".into(),
                version: "0.1.0".into(),
                workspace_member: true,
                features: vec![],
                targets: vec!["bin".into()],
            },
            PackageNode {
                id: "dep".into(),
                name: "dep".into(),
                version: "1.0.0".into(),
                workspace_member: false,
                features: vec!["std".into()],
                targets: vec!["lib".into()],
            },
        ];
        let workspace = WorkspaceModel {
            workspace_root: PathBuf::from("/fixture"),
            target_directory: PathBuf::from("/fixture/target"),
            packages,
            edges: vec![DependencyEdge {
                package: "app".into(),
                dependency: "dep".into(),
            }],
        };
        let timing = TimingData {
            wall_time_seconds: 4.0,
            source: "fixture.html".into(),
            units: vec![
                CrateTiming {
                    name: "dep".into(),
                    version: Some("1.0.0".into()),
                    target: "lib".into(),
                    mode: "build".into(),
                    start_seconds: 0.0,
                    duration_seconds: 2.5,
                    rmeta_seconds: Some(1.0),
                },
                CrateTiming {
                    name: "app".into(),
                    version: Some("0.1.0".into()),
                    target: "bin".into(),
                    mode: "build".into(),
                    start_seconds: 2.5,
                    duration_seconds: 1.5,
                    rmeta_seconds: None,
                },
            ],
        };
        (workspace, timing)
    }

    #[test]
    fn calculates_summary_and_path() {
        let (workspace, timing) = fixture();
        let report = analyze(&workspace, &timing);
        assert_eq!(report.summary.total_build_time_seconds, 4.0);
        assert_eq!(report.summary.critical_path_seconds, 4.0);
        assert_eq!(report.packages[0].name, "dep");
    }
}
