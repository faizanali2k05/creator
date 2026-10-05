use crate::model::{BuildSummary, DuplicateDependency, PackageAnalysis, Recommendation, Severity};

#[must_use]
pub fn generate_recommendations(
    summary: &BuildSummary,
    packages: &[PackageAnalysis],
    duplicates: &[DuplicateDependency],
) -> Vec<Recommendation> {
    let mut recommendations = Vec::new();
    if let Some(top) = packages.first().filter(|package| {
        summary.total_build_time_seconds > 0.0
            && package.duration_seconds / summary.total_build_time_seconds >= 0.20
    }) {
        let share = top.duration_seconds / summary.total_build_time_seconds * 100.0;
        recommendations.push(Recommendation {
            id: "dominant-crate".into(),
            severity: if share >= 40.0 {
                Severity::High
            } else {
                Severity::Medium
            },
            title: format!("{} dominates observed compilation", top.name),
            action: "Inspect this crate's enabled features and code-generation workload first."
                .into(),
            evidence: vec![format!(
                "{:.2}s ({share:.0}% of wall time)",
                top.duration_seconds
            )],
        });
    }
    if !duplicates.is_empty() {
        recommendations.push(Recommendation {
            id: "duplicate-versions".into(),
            severity: Severity::Medium,
            title: "Multiple versions of the same dependency are compiled".into(),
            action:
                "Run `cargo tree -d` and align compatible version requirements where practical."
                    .into(),
            evidence: duplicates
                .iter()
                .map(|duplicate| format!("{}: {}", duplicate.name, duplicate.versions.join(", ")))
                .collect(),
        });
    }
    let feature_heavy = packages
        .iter()
        .filter(|package| package.activated_features.len() >= 10)
        .take(5)
        .collect::<Vec<_>>();
    if !feature_heavy.is_empty() {
        recommendations.push(Recommendation {
            id: "broad-feature-set".into(),
            severity: Severity::Medium,
            title: "Some dependencies have broad activated feature sets".into(),
            action: "Use `cargo build-doctor features` and audit whether default features can be narrowed; activation alone does not prove a feature is unused.".into(),
            evidence: feature_heavy
                .iter()
                .map(|package| format!("{} activates {} features", package.name, package.activated_features.len()))
                .collect(),
        });
    }
    add_time_share(
        &mut recommendations,
        "build-script-cost",
        "Build scripts consume a material share of the build",
        "Check whether generated outputs are stable and build-script rerun triggers are narrowly declared.",
        summary.build_script_time_seconds,
        summary.total_build_time_seconds,
    );
    add_time_share(
        &mut recommendations,
        "proc-macro-cost",
        "Proc-macro crates contribute material compile time",
        "Audit proc-macro dependencies and features; stable timings measure compiling the macro crates, not expansion time.",
        summary.proc_macro_time_seconds,
        summary.total_build_time_seconds,
    );
    if let Some(package) = packages
        .iter()
        .filter(|package| package.workspace_member && package.dependent_fan_out >= 5)
        .max_by_key(|package| package.dependent_fan_out)
    {
        recommendations.push(Recommendation {
            id: "workspace-propagation-risk".into(),
            severity: Severity::Medium,
            title: format!("Changes to {} can propagate broadly", package.name),
            action: "Keep frequently changed interfaces small or split stable code from volatile code when that matches the domain.".into(),
            evidence: vec![format!("{} direct workspace/dependency graph dependents", package.dependent_fan_out)],
        });
    }
    recommendations.sort_by(|left, right| {
        right
            .severity
            .cmp(&left.severity)
            .then_with(|| left.id.cmp(&right.id))
    });
    recommendations
}

fn add_time_share(
    output: &mut Vec<Recommendation>,
    id: &str,
    title: &str,
    action: &str,
    seconds: f64,
    wall_seconds: f64,
) {
    if wall_seconds <= 0.0 || seconds / wall_seconds < 0.10 {
        return;
    }
    let share = seconds / wall_seconds * 100.0;
    output.push(Recommendation {
        id: id.to_owned(),
        severity: if share >= 25.0 {
            Severity::High
        } else {
            Severity::Low
        },
        title: title.to_owned(),
        action: action.to_owned(),
        evidence: vec![format!(
            "{seconds:.2}s ({share:.0}% of wall time; unit times may overlap)"
        )],
    });
}
