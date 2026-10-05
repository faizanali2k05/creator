use std::collections::HashSet;
use std::path::Path;

use anyhow::{Context, Result};
use cargo_metadata::MetadataCommand;

use crate::model::{DependencyEdge, PackageNode, WorkspaceModel};

/// Load Cargo metadata and normalize its resolved workspace graph.
///
/// # Errors
///
/// Returns an error when Cargo cannot load metadata for the selected manifest.
pub fn load_workspace(manifest_path: Option<&Path>) -> Result<WorkspaceModel> {
    let mut command = MetadataCommand::new();
    if let Some(path) = manifest_path {
        command.manifest_path(path);
    }
    let metadata = command.exec().with_context(|| {
        let hint = manifest_path.map_or_else(
            || "Cargo.toml in the current directory".to_owned(),
            |path| path.display().to_string(),
        );
        format!("could not read Cargo workspace metadata from {hint}; run `cargo metadata` to inspect the underlying error")
    })?;

    let members: HashSet<_> = metadata.workspace_members.iter().collect();
    let mut packages = Vec::with_capacity(metadata.packages.len());
    for package in &metadata.packages {
        let features = metadata
            .resolve
            .as_ref()
            .and_then(|resolve| resolve.nodes.iter().find(|node| node.id == package.id))
            .map_or_else(Vec::new, |node| node.features.clone());
        packages.push(PackageNode {
            id: package.id.to_string(),
            name: package.name.clone(),
            version: package.version.to_string(),
            workspace_member: members.contains(&package.id),
            features,
            targets: package
                .targets
                .iter()
                .flat_map(|target| target.kind.iter().cloned())
                .collect(),
        });
    }

    let edges = metadata.resolve.map_or_else(Vec::new, |resolve| {
        resolve
            .nodes
            .into_iter()
            .flat_map(|node| {
                let package = node.id.to_string();
                node.dependencies
                    .into_iter()
                    .map(move |dependency| DependencyEdge {
                        package: package.clone(),
                        dependency: dependency.to_string(),
                    })
            })
            .collect()
    });

    Ok(WorkspaceModel {
        workspace_root: metadata.workspace_root.into_std_path_buf(),
        target_directory: metadata.target_directory.into_std_path_buf(),
        packages,
        edges,
    })
}
