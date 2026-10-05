use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use anyhow::{bail, Context, Result};
use serde_json::Value;

use crate::model::{AnalysisReport, CrateTiming, TimingData};

pub enum TimingInput {
    Timing(TimingData),
    NativeReport(AnalysisReport),
}

/// Run a stable Cargo build and ask Cargo to emit its timing HTML report.
///
/// # Errors
///
/// Returns an error when Cargo cannot be started or the requested build fails.
pub fn build_with_timings(manifest_path: Option<&Path>, build_args: &[String]) -> Result<()> {
    let mut command = Command::new("cargo");
    command.arg("build").arg("--timings");
    if let Some(path) = manifest_path {
        command.arg("--manifest-path").arg(path);
    }
    command.args(build_args);
    let status = command.status().context(
        "failed to start `cargo build --timings`; verify that Cargo is installed and on PATH",
    )?;
    if !status.success() {
        bail!("`cargo build --timings` failed with {status}; fix the Cargo build error above, then run the doctor again");
    }
    Ok(())
}

/// Find Cargo's newest stable HTML timing report under a target directory.
///
/// # Errors
///
/// Returns an error when Cargo has not created a readable timing report.
pub fn find_latest_timing_report(target_directory: &Path) -> Result<PathBuf> {
    let directory = target_directory.join("cargo-timings");
    let entries = fs::read_dir(&directory).with_context(|| {
        format!(
            "Cargo did not create {}; ensure this Cargo version supports stable `--timings`",
            directory.display()
        )
    })?;
    entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "html"))
        .max_by_key(|entry| {
            entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH)
        })
        .map(|entry| entry.path())
        .with_context(|| {
            format!(
                "no Cargo timing HTML report found in {}; run `cargo build --timings` first",
                directory.display()
            )
        })
}

/// Import either a versioned doctor report or a stable Cargo timing report.
///
/// # Errors
///
/// Returns an error when the file cannot be read, is malformed, or uses an
/// unsupported doctor JSON schema version.
pub fn load_report(path: &Path) -> Result<TimingInput> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("could not read report {}", path.display()))?;
    if path.extension().is_some_and(|ext| ext == "json") || content.trim_start().starts_with('{') {
        if let Ok(report) = serde_json::from_str::<AnalysisReport>(&content) {
            if report.schema_version != crate::model::SCHEMA_VERSION {
                bail!(
                    "unsupported report schema version {}; this build supports version {}",
                    report.schema_version,
                    crate::model::SCHEMA_VERSION
                );
            }
            return Ok(TimingInput::NativeReport(report));
        }
        if let Ok(timing) = serde_json::from_str::<TimingData>(&content) {
            return Ok(TimingInput::Timing(timing));
        }
    }
    parse_cargo_html(&content, path).map(TimingInput::Timing)
}

fn parse_cargo_html(content: &str, path: &Path) -> Result<TimingData> {
    let units_value = extract_js_value(content, "UNIT_DATA")
        .context("Cargo timing report has no UNIT_DATA section; pass an unmodified stable Cargo timing HTML report")?;
    let units_array = units_value
        .as_array()
        .context("UNIT_DATA in Cargo timing report is not an array")?;
    let units = units_array
        .iter()
        .filter_map(parse_unit)
        .collect::<Vec<_>>();
    if units.is_empty() {
        bail!("Cargo timing report contained no recognizable compilation units");
    }
    let declared = extract_js_value(content, "DURATION").and_then(|value| value.as_f64());
    let observed = units
        .iter()
        .map(|unit| unit.start_seconds + unit.duration_seconds)
        .fold(0.0_f64, f64::max);
    Ok(TimingData {
        wall_time_seconds: declared.unwrap_or(observed),
        units,
        source: path.display().to_string(),
    })
}

fn parse_unit(value: &Value) -> Option<CrateTiming> {
    let object = value.as_object()?;
    let string = |keys: &[&str]| {
        keys.iter()
            .find_map(|key| object.get(*key).and_then(Value::as_str))
            .map(str::to_owned)
    };
    let number = |keys: &[&str]| {
        keys.iter()
            .find_map(|key| object.get(*key).and_then(Value::as_f64))
    };
    Some(CrateTiming {
        name: string(&["name", "package_name"])?,
        version: string(&["version"]),
        target: string(&["target", "target_kind", "kind"]).unwrap_or_else(|| "unknown".to_owned()),
        mode: string(&["mode"]).unwrap_or_else(|| "build".to_owned()),
        start_seconds: number(&["start"]).unwrap_or(0.0),
        duration_seconds: number(&["duration"])?,
        rmeta_seconds: number(&["rmeta_time", "rmeta_seconds"]),
    })
}

fn extract_js_value(content: &str, variable: &str) -> Option<Value> {
    let marker = content.find(variable)?;
    let after = &content[marker + variable.len()..];
    let equals = after.find('=')?;
    let text = after[equals + 1..].trim_start();
    let first = text.chars().next()?;
    if first != '[' && first != '{' {
        let end = text.find(';').unwrap_or(text.len());
        return serde_json::from_str(text[..end].trim()).ok();
    }
    let close = if first == '[' { ']' } else { '}' };
    let mut depth = 0_u32;
    let mut in_string = false;
    let mut escaped = false;
    for (index, ch) in text.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        if ch == '"' {
            in_string = true;
        } else if ch == first {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth == 0 {
                return serde_json::from_str(&text[..=index]).ok();
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_nested_javascript_json() {
        let value = extract_js_value(
            "var UNIT_DATA = [{\"name\":\"a]b\",\"x\":{\"a\":1}}];",
            "UNIT_DATA",
        )
        .unwrap();
        assert_eq!(value[0]["name"], "a]b");
    }
}
