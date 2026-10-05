use std::hint::black_box;

use cargo_build_doctor::analyzer::analyze;
use cargo_build_doctor::model::{
    CrateTiming, DependencyEdge, PackageNode, TimingData, WorkspaceModel,
};
use criterion::{criterion_group, criterion_main, Criterion};

fn benchmark_analysis(criterion: &mut Criterion) {
    let packages = (0..500)
        .map(|index| PackageNode {
            id: format!("p{index}"),
            name: format!("p{index}"),
            version: "1.0.0".into(),
            workspace_member: index == 499,
            features: vec!["default".into()],
            targets: vec!["lib".into()],
        })
        .collect::<Vec<_>>();
    let edges = (1..500)
        .map(|index| DependencyEdge {
            package: format!("p{index}"),
            dependency: format!("p{}", index - 1),
        })
        .collect();
    let units = (0..500)
        .map(|index| CrateTiming {
            name: format!("p{index}"),
            version: Some("1.0.0".into()),
            target: "lib".into(),
            mode: "build".into(),
            start_seconds: f64::from(index) / 10.0,
            duration_seconds: 0.1,
            rmeta_seconds: None,
        })
        .collect();
    let workspace = WorkspaceModel {
        workspace_root: "/fixture".into(),
        target_directory: "/fixture/target".into(),
        packages,
        edges,
    };
    let timing = TimingData {
        wall_time_seconds: 50.0,
        units,
        source: "benchmark".into(),
    };
    criterion.bench_function("analyze_500_package_chain", |bencher| {
        bencher.iter(|| black_box(analyze(black_box(&workspace), black_box(&timing))));
    });
}

criterion_group!(benches, benchmark_analysis);
criterion_main!(benches);
