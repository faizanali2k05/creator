use std::fmt::Write as _;

use anyhow::Result;

use crate::model::{AnalysisReport, ComparisonReport, WorkspaceModel};

#[must_use]
pub fn analysis_terminal(report: &AnalysisReport) -> String {
    let mut output = String::new();
    let summary = &report.summary;
    writeln!(
        output,
        "Build time: {:.2}s",
        summary.total_build_time_seconds
    )
    .unwrap();
    writeln!(
        output,
        "Critical path: {:.2}s",
        summary.critical_path_seconds
    )
    .unwrap();
    writeln!(
        output,
        "Summed unit time: {:.2}s",
        summary.summed_unit_time_seconds
    )
    .unwrap();
    writeln!(output).unwrap();
    writeln!(output, "Top bottlenecks").unwrap();
    let timed = report
        .packages
        .iter()
        .filter(|package| package.duration_seconds > 0.0)
        .take(10)
        .collect::<Vec<_>>();
    if timed.is_empty() {
        writeln!(output, "  No package timings could be matched.").unwrap();
    } else {
        for (index, package) in timed.iter().enumerate() {
            writeln!(
                output,
                "{:>2}. {:<28} {:>8.2}s",
                index + 1,
                format!("{} {}", package.name, package.version),
                package.duration_seconds
            )
            .unwrap();
        }
    }
    writeln!(output).unwrap();
    writeln!(output, "Observed categories").unwrap();
    writeln!(
        output,
        "  Build scripts: {:.2}s",
        summary.build_script_time_seconds
    )
    .unwrap();
    writeln!(
        output,
        "  Proc-macro crates: {:.2}s",
        summary.proc_macro_time_seconds
    )
    .unwrap();
    writeln!(output).unwrap();
    writeln!(output, "Recommendations").unwrap();
    if report.recommendations.is_empty() {
        writeln!(
            output,
            "  No evidence-backed recommendations crossed the reporting thresholds."
        )
        .unwrap();
    } else {
        for recommendation in &report.recommendations {
            writeln!(
                output,
                "{}  {}",
                recommendation.severity, recommendation.title
            )
            .unwrap();
            writeln!(output, "      Action: {}", recommendation.action).unwrap();
            for evidence in &recommendation.evidence {
                writeln!(output, "      Evidence: {evidence}").unwrap();
            }
        }
    }
    output
}

#[must_use]
pub fn comparison_terminal(comparison: &ComparisonReport) -> String {
    let mut output = String::new();
    writeln!(output, "Before: {:.2}s", comparison.before_seconds).unwrap();
    writeln!(output, "After:  {:.2}s", comparison.after_seconds).unwrap();
    writeln!(
        output,
        "Change: {:+.2}s ({:+.1}%)",
        comparison.change_seconds, comparison.change_percent
    )
    .unwrap();
    if !comparison.regressions.is_empty() {
        writeln!(output, "\nLargest regressions").unwrap();
        for delta in comparison.regressions.iter().take(10) {
            writeln!(
                output,
                "  {:<32} {:+.2}s",
                delta.package, delta.change_seconds
            )
            .unwrap();
        }
    }
    if !comparison.improvements.is_empty() {
        writeln!(output, "\nLargest improvements").unwrap();
        for delta in comparison.improvements.iter().rev().take(10) {
            writeln!(
                output,
                "  {:<32} {:+.2}s",
                delta.package, delta.change_seconds
            )
            .unwrap();
        }
    }
    output
}

#[must_use]
pub fn dependencies_terminal(workspace: &WorkspaceModel) -> String {
    let mut output = String::new();
    writeln!(
        output,
        "Dependency graph ({} packages)",
        workspace.packages.len()
    )
    .unwrap();
    for package in &workspace.packages {
        let dependencies = workspace
            .edges
            .iter()
            .filter(|edge| edge.package == package.id)
            .filter_map(|edge| {
                workspace
                    .packages
                    .iter()
                    .find(|candidate| candidate.id == edge.dependency)
            })
            .map(|dependency| format!("{} {}", dependency.name, dependency.version))
            .collect::<Vec<_>>();
        writeln!(
            output,
            "{} {} -> {}",
            package.name,
            package.version,
            if dependencies.is_empty() {
                "(none)".to_owned()
            } else {
                dependencies.join(", ")
            }
        )
        .unwrap();
    }
    output
}

#[must_use]
pub fn features_terminal(workspace: &WorkspaceModel) -> String {
    let mut output = String::new();
    writeln!(output, "Activated features").unwrap();
    for package in &workspace.packages {
        if !package.features.is_empty() {
            writeln!(
                output,
                "{} {}: {}",
                package.name,
                package.version,
                package.features.join(", ")
            )
            .unwrap();
        }
    }
    output
}

/// Serialize a report value as stable, pretty-printed JSON followed by a newline.
///
/// # Errors
///
/// Returns an error when the provided value cannot be serialized as JSON.
pub fn to_json<T: serde::Serialize>(value: &T) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_report_snapshot() {
        let (workspace, timing) = crate::analyzer::tests::fixture();
        let report = crate::analyzer::analyze(&workspace, &timing);
        insta::assert_snapshot!(analysis_terminal(&report), @r###"
        Build time: 4.00s
        Critical path: 4.00s
        Summed unit time: 4.00s

        Top bottlenecks
         1. dep 1.0.0                        2.50s
         2. app 0.1.0                        1.50s

        Observed categories
          Build scripts: 0.00s
          Proc-macro crates: 0.00s

        Recommendations
        HIGH  dep dominates observed compilation
              Action: Inspect this crate's enabled features and code-generation workload first.
              Evidence: 2.50s (62% of wall time)
        "###);
    }
}
