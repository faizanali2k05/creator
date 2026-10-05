use std::path::Path;

use cargo_build_doctor::cargo::{load_report, TimingInput};

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: cargo run --example inspect_report -- <report>");
        return Ok(());
    };
    match load_report(Path::new(&path))? {
        TimingInput::Timing(timing) => println!("{} compilation units", timing.units.len()),
        TimingInput::NativeReport(report) => println!("schema version {}", report.schema_version),
    }
    Ok(())
}
