use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};

use crate::analyzer::{analyze, compare_reports};
use crate::cargo::{
    build_with_timings, find_latest_timing_report, load_report, load_workspace, TimingInput,
};
use crate::model::{AnalysisReport, WorkspaceModel};
use crate::report;

#[derive(Debug, Parser)]
#[command(
    name = "cargo-build-doctor",
    version,
    about = "Explain why a Rust build is slow"
)]
pub struct Cli {
    /// Emit stable, versioned JSON instead of terminal output.
    #[arg(long, global = true)]
    json: bool,

    /// Path to the workspace or package Cargo.toml.
    #[arg(long, global = true, value_name = "PATH")]
    manifest_path: Option<PathBuf>,

    /// Exit with code 3 when build wall time exceeds this many seconds.
    #[arg(long, global = true, value_name = "SECONDS")]
    fail_if_build_time_over: Option<f64>,

    /// Exit with code 3 when a comparison regresses by more than this percentage.
    #[arg(long, global = true, value_name = "PERCENT")]
    fail_if_regression_percent: Option<f64>,

    #[command(subcommand)]
    command: Option<Command>,

    /// Extra arguments passed to `cargo build`; place them after `--`.
    #[arg(last = true)]
    build_args: Vec<String>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Analyze an existing Cargo HTML timing report or doctor JSON report.
    Analyze { report: PathBuf },
    /// Display the resolved dependency graph and fan-out inputs.
    Deps,
    /// Display activated features from Cargo's resolved graph.
    Features,
    /// Compare two versioned doctor JSON reports.
    Compare { before: PathBuf, after: PathBuf },
}

/// Parse command-line arguments and execute the selected doctor command.
///
/// # Errors
///
/// Returns an error for invalid project metadata, failed Cargo builds, invalid
/// reports, or stdout write failures.
pub fn run() -> Result<u8> {
    let cli = Cli::parse_from(normalized_args());
    execute(&cli)
}

fn normalized_args() -> Vec<OsString> {
    let mut args = std::env::args_os().collect::<Vec<_>>();
    if args
        .get(1)
        .is_some_and(|argument| argument == "build-doctor")
    {
        args.remove(1);
    }
    args
}

fn execute(cli: &Cli) -> Result<u8> {
    match &cli.command {
        None => {
            let workspace = load_workspace(cli.manifest_path.as_deref())?;
            build_with_timings(cli.manifest_path.as_deref(), &cli.build_args)?;
            let timing_path = find_latest_timing_report(&workspace.target_directory)?;
            let report = analyze_input(&timing_path, &workspace)?;
            print_analysis(&report, cli.json)?;
            Ok(threshold_exit(&report, cli.fail_if_build_time_over))
        }
        Some(Command::Analyze { report: path }) => {
            let report = match load_report(path)? {
                TimingInput::NativeReport(report) => report,
                TimingInput::Timing(timing) => {
                    let workspace = load_workspace(cli.manifest_path.as_deref())?;
                    analyze(&workspace, &timing)
                }
            };
            print_analysis(&report, cli.json)?;
            Ok(threshold_exit(&report, cli.fail_if_build_time_over))
        }
        Some(Command::Deps) => {
            reject_build_args(&cli.build_args)?;
            let workspace = load_workspace(cli.manifest_path.as_deref())?;
            let output = if cli.json {
                report::to_json(&workspace)?
            } else {
                report::dependencies_terminal(&workspace)
            };
            write_stdout(&output)?;
            Ok(0)
        }
        Some(Command::Features) => {
            reject_build_args(&cli.build_args)?;
            let workspace = load_workspace(cli.manifest_path.as_deref())?;
            let output = if cli.json {
                report::to_json(&workspace.packages)?
            } else {
                report::features_terminal(&workspace)
            };
            write_stdout(&output)?;
            Ok(0)
        }
        Some(Command::Compare { before, after }) => {
            reject_build_args(&cli.build_args)?;
            let before = load_native(before)?;
            let after = load_native(after)?;
            let comparison = compare_reports(&before, &after);
            let failed = cli
                .fail_if_regression_percent
                .is_some_and(|threshold| comparison.change_percent > threshold);
            let output = if cli.json {
                report::to_json(&comparison)?
            } else {
                report::comparison_terminal(&comparison)
            };
            write_stdout(&output)?;
            Ok(if failed { 3 } else { 0 })
        }
    }
}

fn analyze_input(path: &Path, workspace: &WorkspaceModel) -> Result<AnalysisReport> {
    match load_report(path)? {
        TimingInput::Timing(timing) => Ok(analyze(workspace, &timing)),
        TimingInput::NativeReport(report) => Ok(report),
    }
}

fn load_native(path: &Path) -> Result<AnalysisReport> {
    match load_report(path).with_context(|| format!("could not load comparison input {}", path.display()))? {
        TimingInput::NativeReport(report) => Ok(report),
        TimingInput::Timing(_) => bail!("comparison input {} is a Cargo timing report; first convert it with `cargo build-doctor analyze {} --json`", path.display(), path.display()),
    }
}

fn print_analysis(report: &AnalysisReport, json: bool) -> Result<()> {
    let output = if json {
        report::to_json(report)?
    } else {
        report::analysis_terminal(report)
    };
    write_stdout(&output)
}

fn threshold_exit(report: &AnalysisReport, threshold: Option<f64>) -> u8 {
    if threshold.is_some_and(|limit| report.summary.total_build_time_seconds > limit) {
        3
    } else {
        0
    }
}

fn reject_build_args(args: &[String]) -> Result<()> {
    if args.is_empty() {
        Ok(())
    } else {
        bail!("build arguments after `--` are only valid when running a live diagnosis")
    }
}

fn write_stdout(content: &str) -> Result<()> {
    match io::stdout().write_all(content.as_bytes()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(error).context("could not write report to stdout"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_time_threshold_has_dedicated_exit_code() {
        let (workspace, timing) = crate::analyzer::tests::fixture();
        let report = analyze(&workspace, &timing);
        assert_eq!(threshold_exit(&report, Some(3.9)), 3);
        assert_eq!(threshold_exit(&report, Some(4.0)), 0);
    }
}
