use std::collections::BTreeMap;

use crate::model::{AnalysisReport, ComparisonReport, PackageDelta, SCHEMA_VERSION};

#[must_use]
pub fn compare_reports(before: &AnalysisReport, after: &AnalysisReport) -> ComparisonReport {
    let before_packages: BTreeMap<_, _> = before
        .packages
        .iter()
        .map(|package| {
            (
                (package.name.as_str(), package.version.as_str()),
                package.duration_seconds,
            )
        })
        .collect();
    let after_packages: BTreeMap<_, _> = after
        .packages
        .iter()
        .map(|package| {
            (
                (package.name.as_str(), package.version.as_str()),
                package.duration_seconds,
            )
        })
        .collect();
    let mut deltas = before_packages
        .keys()
        .chain(after_packages.keys())
        .copied()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|key| {
            let old = before_packages.get(&key).copied().unwrap_or(0.0);
            let new = after_packages.get(&key).copied().unwrap_or(0.0);
            PackageDelta {
                package: format!("{} {}", key.0, key.1),
                before_seconds: old,
                after_seconds: new,
                change_seconds: new - old,
                change_percent: (old > 0.0).then(|| ((new - old) / old) * 100.0),
            }
        })
        .collect::<Vec<_>>();
    deltas.sort_by(|left, right| right.change_seconds.total_cmp(&left.change_seconds));
    let (regressions, improvements): (Vec<_>, Vec<_>) = deltas
        .into_iter()
        .partition(|delta| delta.change_seconds > 0.0);
    let before_seconds = before.summary.total_build_time_seconds;
    let after_seconds = after.summary.total_build_time_seconds;
    ComparisonReport {
        schema_version: SCHEMA_VERSION,
        before_seconds,
        after_seconds,
        change_seconds: after_seconds - before_seconds,
        change_percent: if before_seconds > 0.0 {
            ((after_seconds - before_seconds) / before_seconds) * 100.0
        } else {
            0.0
        },
        regressions,
        improvements: improvements
            .into_iter()
            .filter(|delta| delta.change_seconds < 0.0)
            .collect(),
    }
}
