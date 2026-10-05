use std::collections::{HashMap, HashSet};

use crate::model::WorkspaceModel;

pub fn critical_path(workspace: &WorkspaceModel, durations: &HashMap<String, f64>) -> f64 {
    let dependencies =
        workspace
            .edges
            .iter()
            .fold(HashMap::<&str, Vec<&str>>::new(), |mut graph, edge| {
                graph
                    .entry(edge.package.as_str())
                    .or_default()
                    .push(edge.dependency.as_str());
                graph
            });
    let mut memo = HashMap::new();
    workspace
        .packages
        .iter()
        .map(|package| {
            longest(
                &package.id,
                &dependencies,
                durations,
                &mut memo,
                &mut HashSet::new(),
            )
        })
        .fold(0.0, f64::max)
}

fn longest<'a>(
    node: &'a str,
    graph: &HashMap<&'a str, Vec<&'a str>>,
    durations: &HashMap<String, f64>,
    memo: &mut HashMap<&'a str, f64>,
    visiting: &mut HashSet<&'a str>,
) -> f64 {
    if let Some(value) = memo.get(node) {
        return *value;
    }
    if !visiting.insert(node) {
        return 0.0;
    }
    let dependency_path = graph.get(node).map_or(0.0, |dependencies| {
        dependencies
            .iter()
            .map(|dependency| longest(dependency, graph, durations, memo, visiting))
            .fold(0.0, f64::max)
    });
    visiting.remove(node);
    let value = durations.get(node).copied().unwrap_or(0.0) + dependency_path;
    memo.insert(node, value);
    value
}
